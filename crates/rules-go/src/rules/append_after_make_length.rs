use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EXPR_LIST, INDEX_EXPR, NAME, SHORT_VAR_DECL, SLICE_EXPR, SLICE_TYPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{arguments, enclosing_function, int_value, is_builtin_call, unparen};

/// ```go
/// names := make([]string, len(users))
/// for _, u := range users {
///     names = append(names, u.Name)
/// }
/// ```
/// `make` with a length creates that many zero values, and `append` adds after them, so
/// the result has twice the length and starts with empty strings. Either the length was
/// meant as a capacity, `make([]string, 0, len(users))`, or the elements were meant to be
/// assigned by index.
///
/// The slice must be a local variable declared with `make` of a slice type and a length
/// that is not an integer literal, without a capacity argument, and the same function must
/// append to it with `v = append(v, ...)` and never assign one of its elements by index,
/// slice it, or pass it to `copy` or another function, any of which may fill the length
/// first.
pub(crate) struct AppendAfterMakeLength(RuleInfo);

impl AppendAfterMakeLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "append-after-make-length",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a slice made with a length is appended to, so the values follow that many zero elements",
        ))
    }
}

impl Default for AppendAfterMakeLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AppendAfterMakeLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SHORT_VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in cx.nodes_of(SHORT_VAR_DECL) {
            let Some(name) =
                decl.first_child().and_then(SyntaxNode::first_child).filter(|n| n.kind() == NAME)
            else {
                continue;
            };
            let target = scopes.resolve(name);
            let Target::Decl(Decl { node, value: Some(value), .. }) = target else { continue };
            if node != decl || !made_with_length(&scopes, value) {
                continue;
            }
            let Some(function) = enclosing_function(decl) else { continue };
            let mut appended = None;
            let mut filled = false;
            for use_ in function
                .descendants()
                .filter(|n| n.kind() == NAME && *n != name && scopes.resolve(*n) == target)
            {
                let Some(parent) = use_.parent() else { continue };
                if (parent.kind() == INDEX_EXPR && parent.first_child() == Some(use_) && assigned(parent))
                    || parent.kind() == SLICE_EXPR
                {
                    filled = true;
                } else if parent.kind() == tx0_go::kind::ARG_LIST {
                    let call = parent.parent();
                    if call.is_some_and(|c| is_builtin_call(&scopes, c, "copy")) {
                        filled = true;
                    } else if call.is_some_and(|c| is_builtin_call(&scopes, c, "append"))
                        && parent.first_child() == Some(use_)
                    {
                        if call.is_some_and(|c| assigned_back(c, name.text())) {
                            appended = appended.or(call);
                        }
                    } else {
                        filled = true;
                    }
                }
            }
            let Some(append) = appended.filter(|_| !filled) else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(
                append,
                format!("`{shown}` was made with a length, so this appends after that many zero values"),
            )
            .label(value, "made with a length here")
            .note("give the size as the capacity instead, as in `make(T, 0, n)`")
            .emit();
        }
    }
}

/// Whether an expression is `make([]T, n)` with `n` other than an integer literal.
fn made_with_length(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    if !is_builtin_call(scopes, value, "make") {
        return false;
    }
    let args = arguments(value);
    let [ty, length] = args.as_slice() else { return false };
    // A literal length is more often a deliberate prefix of zero values.
    ty.kind() == SLICE_TYPE && int_value(*length).is_none()
}

/// Whether a call is the value of an assignment `name = call`.
fn assigned_back(call: SyntaxNode<'_>, name: &[u8]) -> bool {
    let Some(values) = call.parent().filter(|l| l.kind() == EXPR_LIST) else { return false };
    let Some(assign) = values.parent().filter(|s| s.kind() == ASSIGN_STMT) else { return false };
    assign
        .first_child()
        .and_then(SyntaxNode::first_child)
        .is_some_and(|t| t.kind() == NAME && t.text() == name)
}

/// Whether an index expression is a target of an assignment.
fn assigned(index: SyntaxNode<'_>) -> bool {
    let Some(list) = index.parent().filter(|l| l.kind() == EXPR_LIST) else { return false };
    list.parent().is_some_and(|s| s.kind() == ASSIGN_STMT && s.first_child() == Some(list))
}

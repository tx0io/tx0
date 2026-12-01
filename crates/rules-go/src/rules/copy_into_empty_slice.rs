use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    CALL_EXPR, COMPOSITE_LIT, LITERAL_VALUE, NAME, RANGE_CLAUSE, SHORT_VAR_DECL, SLICE_TYPE, VAR_SPEC,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, changed_besides, enclosing_function, int_value, is_builtin_call, unparen};

/// ```go
/// dst := make([]byte, 0, len(src))
/// copy(dst, src)
/// ```
/// `copy` copies as many elements as the shorter of the two slices holds, and `dst` has a
/// length of zero, whatever its capacity, so nothing is copied and `dst` stays empty.
/// `make([]byte, len(src))` was meant, or `dst = append(dst, src...)`.
///
/// Reported is `copy` into a local variable declared in the function as a slice of
/// length zero, by `make` with the length `0`, an empty slice literal or `var s []T`,
/// when the function never assigns the variable again, takes its address, ranges over it
/// or asks for its length or capacity.
pub(crate) struct CopyIntoEmptySlice(RuleInfo);

impl CopyIntoEmptySlice {
    pub(crate) fn new() -> Self {
        Self(info(
            "copy-into-empty-slice",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`copy` writes into a slice of length zero, so it copies nothing",
        ))
    }
}

impl Default for CopyIntoEmptySlice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CopyIntoEmptySlice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["copy("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|f| f.text() != b"copy") {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !is_builtin_call(scopes, call, "copy") {
                continue;
            }
            let Some(dst) = arguments(call).first().map(|d| unparen(*d)) else { continue };
            let Some(declared) = empty_slice(scopes, dst) else { continue };
            let name = String::from_utf8_lossy(dst.text()).into_owned();
            cx.report(call, format!("`{name}` has length zero, so `copy` copies nothing into it"))
                .label(declared, "declared empty here")
                .note("make the slice with the length it needs, or use `append`")
                .emit();
        }
    }
}

/// The declaration of a local slice of length zero that a name refers to, if the function
/// never gives it another length or asks for it.
pub(super) fn empty_slice<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    if name.kind() != NAME {
        return None;
    }
    let Target::Decl(Decl { kind: DeclKind::Var, node, value, ty, package_level: false, name: token }) =
        scopes.resolve(name)
    else {
        return None;
    };
    let empty = match value {
        Some(value) => {
            node.kind() == SHORT_VAR_DECL && empty_value(scopes, unparen(value))
                || node.kind() == VAR_SPEC && empty_value(scopes, unparen(value))
        }
        None => node.kind() == VAR_SPEC && ty.is_some_and(|t| t.kind() == SLICE_TYPE),
    };
    if !empty {
        return None;
    }
    let function = enclosing_function(node)?;
    let declared = if node.kind() == SHORT_VAR_DECL { token.text_range().start } else { u32::MAX };
    if changed_besides(function, token.text(), declared) || measured(scopes, function, token.text()) {
        return None;
    }
    Some(node)
}

/// Whether a value is a slice of length zero: `make([]T, 0)`, `make([]T, 0, n)` or `[]T{}`.
fn empty_value(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> bool {
    if value.kind() == COMPOSITE_LIT {
        return value.first_child().is_some_and(|t| t.kind() == SLICE_TYPE)
            && value.child(LITERAL_VALUE).is_some_and(|v| v.first_child().is_none());
    }
    if !is_builtin_call(scopes, value, "make") {
        return false;
    }
    let args = arguments(value);
    args.first().is_some_and(|t| t.kind() == SLICE_TYPE) && args.get(1).and_then(|l| int_value(*l)) == Some(0)
}

/// Whether the function asks for the length or capacity of a variable of this name, or
/// ranges over it, which may keep the access from running.
fn measured(scopes: &Scopes<'_>, function: SyntaxNode<'_>, name: &[u8]) -> bool {
    function.descendants().filter(|n| n.kind() == NAME && n.text() == name).any(|n| {
        let Some(parent) = n.parent() else { return false };
        if parent.kind() == RANGE_CLAUSE {
            return true;
        }
        let call = parent.parent();
        parent.kind() == tx0_go::kind::ARG_LIST
            && call.is_some_and(|c| is_builtin_call(scopes, c, "len") || is_builtin_call(scopes, c, "cap"))
    })
}

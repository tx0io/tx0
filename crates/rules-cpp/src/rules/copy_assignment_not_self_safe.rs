use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    AMP, AMP2, CONST_KW, DELETE_EXPR, EQ, EXPR_STMT, FIELD_EXPR, FUNCTION_DEF, NAME_REF, OPERATOR_NAME,
    THIS_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::{body, declarator_name, function_declarator, params};
use crate::syntax::unparen;

/// `Buffer &operator=(const Buffer &other) { delete[] data_; data_ = copy(other.data_); }`:
/// when an object is assigned to itself, `other` is the object, so the copy reads the
/// memory just deleted. Self-assignment happens through aliases, as in `a[i] = a[j]` or
/// `std::swap` on equal elements, and the read is undefined.
///
/// A test `if (this == &other)` before the deletion, or copying into a new allocation
/// before deleting the old one, or copy and swap, makes the operator safe.
///
/// The rule looks at copy assignment operators, taking a `const` reference, whose body
/// deletes a member with a statement of its own and afterwards reads the same member of the
/// parameter, and that neither take the address of the parameter, as `this == &other`
/// does, nor call `swap`.
pub(crate) struct CopyAssignmentNotSelfSafe(RuleInfo);

impl CopyAssignmentNotSelfSafe {
    pub(crate) fn new() -> Self {
        Self(info(
            "copy-assignment-not-self-safe",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-416"],
            "a copy assignment operator deletes a member before it reads the source, which is the same object on self-assignment",
        ))
    }
}

impl Default for CopyAssignmentNotSelfSafe {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CopyAssignmentNotSelfSafe {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("operator") || !cx.text_has("delete") {
            return;
        }
        let scopes = crate::scope::Scopes::of(cx);
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = function_declarator(def) else { continue };
            let Some(name) = declarator_name(declarator) else { continue };
            let operator = if name.kind() == OPERATOR_NAME {
                Some(name)
            } else {
                name.children().last().filter(|n| n.kind() == OPERATOR_NAME)
            };
            if !operator.is_some_and(|o| o.child_token(EQ).is_some() && o.tokens().count() == 2) {
                continue;
            }
            let all = params(declarator);
            let [param] = all.as_slice() else { continue };
            let Some(source) = copy_source(*param) else { continue };
            let Some(block) = body(def) else { continue };
            // `this == &other`, `&other != this`, `std::addressof(other)` or copy and swap.
            let tokens: Vec<_> = block.tokens().collect();
            let guarded = tokens.windows(2).any(|w| w[0].kind() == AMP && w[1].text() == source)
                || tokens.iter().any(|t| matches!(t.text(), b"swap" | b"addressof" | b"__builtin_addressof"));
            if guarded {
                continue;
            }
            let statements: Vec<_> = block.children().collect();
            let Some((index, delete, member)) = statements.iter().enumerate().find_map(|(i, s)| {
                let expr = (s.kind() == EXPR_STMT).then(|| s.first_child()).flatten().map(unparen)?;
                let member = (expr.kind() == DELETE_EXPR).then(|| deleted_member(expr)).flatten()?;
                Some((i, expr, member))
            }) else {
                continue;
            };
            let reads_source = statements[index + 1..].iter().any(|s| {
                s.descendants().any(|n| {
                    n.kind() == FIELD_EXPR
                        && n.first_child()
                            .map(unparen)
                            .is_some_and(|o| o.kind() == NAME_REF && o.text() == source)
                        && n.children().nth(1).is_some_and(|m| m.text() == member)
                })
            });
            if !reads_source || !as_written(&scopes, delete) {
                continue;
            }
            let shown = String::from_utf8_lossy(source);
            cx.report(
                delete,
                format!(
                    "on self-assignment `{shown}` is this object, and this deletes what is read from it later"
                ),
            )
            .note(format!("test `if (this == &{shown}) return *this;` first, or copy before deleting"))
            .emit();
        }
    }
}

/// The name of a parameter declared as a `const` lvalue reference.
fn copy_source(param: SyntaxNode<'_>) -> Option<&[u8]> {
    let tokens: Vec<_> = param.tokens().collect();
    if !tokens.iter().any(|t| t.kind() == CONST_KW)
        || !tokens.iter().any(|t| t.kind() == AMP)
        || tokens.iter().any(|t| t.kind() == AMP2)
    {
        return None;
    }
    let last = tokens.last()?;
    (last.kind() == tx0_cpp::kind::IDENT).then(|| last.text())
}

/// The member a `delete` deletes, written as a plain name or `this->name`.
fn deleted_member(delete: SyntaxNode<'_>) -> Option<&[u8]> {
    let operand = unparen(delete.children().last()?);
    if operand.kind() == NAME_REF {
        return Some(operand.text());
    }
    let this = operand.first_child()?.first_token()?.kind() == THIS_KW;
    (operand.kind() == FIELD_EXPR && this).then(|| operand.children().nth(1).map(SyntaxNode::text)).flatten()
}

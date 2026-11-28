use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{ASSIGN_EXPR, BINARY_EXPR, EQ, INIT_DECLARATOR, SLASH};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, type_of};

/// `double ratio = done / total;` with integer `done` and `total`: the division is done in
/// integers and the fraction is gone before the value becomes a `double`. Converting one
/// operand first, `(double)done / total`, keeps it.
///
/// Both operands must be integer literals or names the file declares with an integer type,
/// and the target a variable the file declares as `float` or `double`.
pub(crate) struct IntegerDivisionToFloating(RuleInfo);

impl IntegerDivisionToFloating {
    pub(crate) fn new() -> Self {
        Self(info(
            "integer-division-to-floating",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-682"],
            "an integer division is stored in a floating variable, after its fraction is already lost",
        ))
    }
}

impl Default for IntegerDivisionToFloating {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntegerDivisionToFloating {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for kind in [ASSIGN_EXPR, INIT_DECLARATOR] {
            for node in cx.nodes_of(kind) {
                if node.child_token(EQ).is_none() {
                    continue;
                }
                let Some(value) = node.children().last().map(unparen) else { continue };
                let Some(op) = operation(value).filter(|o| value.kind() == BINARY_EXPR && o.op() == SLASH)
                else {
                    continue;
                };
                if !integer(&scopes, op.left) || !integer(&scopes, op.right) {
                    continue;
                }
                let floating = if kind == ASSIGN_EXPR {
                    node.first_child().and_then(|t| type_of(&scopes, t))
                } else {
                    let name = node.first_child().and_then(crate::syntax::declarator_name);
                    name.and_then(|n| {
                        crate::facts::function_of(node)
                            .into_iter()
                            .flat_map(tx0_syntax::SyntaxNode::descendants)
                            .filter(|r| r.kind() == tx0_cpp::kind::NAME_REF && r.text() == n.text())
                            .find_map(|r| scopes.decl_of(r).filter(|d| d.node == node))
                            .and_then(|d| crate::types::decl_type(&scopes, &d))
                    })
                };
                let floating = floating.is_some_and(|t| t.derived.is_empty() && t.base == Base::Floating);
                if !floating || !as_written(&scopes, node) {
                    continue;
                }
                cx.report(
                    value,
                    "this integer division drops the fraction before the result becomes floating",
                )
                .note("convert one operand first, as `(double)a / b`")
                .emit();
            }
        }
    }
}

/// Whether an operand is an integer literal or a name declared with an integer type.
fn integer(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    if crate::syntax::literal_token(node).is_some_and(|t| t.kind() == tx0_cpp::kind::INT_LITERAL) {
        return true;
    }
    node.kind() == tx0_cpp::kind::NAME_REF
        && type_of(scopes, node).is_some_and(|t| {
            t.derived.is_empty() && matches!(t.base, Base::Signed | Base::Unsigned | Base::Char)
        })
}

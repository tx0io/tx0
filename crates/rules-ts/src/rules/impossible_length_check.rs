use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{AS_EXPR, BINARY_EXPR, TYPE_ASSERTION};

use super::info;
use crate::syntax::{Constant, constant, member, one_line, operation, recovered, unparen};

/// `items.length >= 0`, `list.size >= 0`: a length or size is never negative, so the test
/// always holds. Usually `> 0` was meant.
///
/// The operand must be a member access named `length` or `size` compared with the literal
/// `0`, on either side. `size < 0`, always false for collections, is left alone: it is
/// also how code validates a `size` read from untrusted data. So are lengths read through
/// an optional chain or from a value cast to another type, where the test tells whether
/// the value has a length at all.
pub(crate) struct ImpossibleLengthCheck(RuleInfo);

impl ImpossibleLengthCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-length-check",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a length or size is tested for being at least 0, which always holds",
        ))
    }
}

impl Default for ImpossibleLengthCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleLengthCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let zero = |e| constant(e) == Some(Constant::Number(0.0));
            let size = |e: SyntaxNode<'_>| {
                member(e).is_some_and(|(object, name)| {
                    (name == "length" || name == "size") && !duck_typed(cx.text(), e, object)
                })
            };
            // Normalize to `size OP 0`.
            let operator = if size(op.left) && zero(op.right) {
                op.operator
            } else if zero(op.left) && size(op.right) {
                match op.operator {
                    "<" => ">",
                    ">" => "<",
                    "<=" => ">=",
                    ">=" => "<=",
                    _ => continue,
                }
            } else {
                continue;
            };
            if operator != ">=" {
                continue;
            }
            let always = "true";
            if recovered(expr) {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` is always {always}, since a length is never negative")).emit();
        }
    }
}

/// Whether the length is read where the value may not have one, so that `>= 0` tests that
/// it does: through an optional chain, where `undefined >= 0` is false, or on a value cast
/// to another type, as `(el as NodeList).length >= 0` tells a list from a single node.
fn duck_typed(text: &str, access: SyntaxNode<'_>, object: SyntaxNode<'_>) -> bool {
    let range = unparen(access).text_range();
    let written = text.get(range.start as usize..range.end as usize).unwrap_or("");
    written.contains("?.") || [AS_EXPR, TYPE_ASSERTION].contains(&unparen(object).kind())
}

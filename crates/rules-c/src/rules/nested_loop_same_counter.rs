use tx0_c::kind::{ASSIGN_EXPR, EQ, FOR_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::{for_parts, stepped, text};
use super::{as_written, info};
use crate::facts::refers_to;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `for (i = 0; i < n; i++) for (i = 0; i < m; i++)`: the inner loop starts the outer
/// loop's counter over and leaves it at its own bound, so the outer loop does not count
/// as written; usually the inner counter was meant to be another variable.
///
/// Both loops must step the same local variable or parameter, and the inner one assign it
/// a value that does not depend on it in its head. An inner loop followed by a `return`,
/// `break` or `goto` is left alone: it runs on the way out, as clean-up loops over the
/// elements handled so far do.
pub(crate) struct NestedLoopSameCounter(RuleInfo);

impl NestedLoopSameCounter {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-loop-same-counter",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a loop nested in another one counts with the same variable and starts it over",
        ))
    }
}

impl Default for NestedLoopSameCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedLoopSameCounter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for outer in cx.nodes_of(FOR_STMT) {
            let Some(parts) = for_parts(outer) else { continue };
            let (Some(step), Some(body)) = (parts.step, parts.body) else { continue };
            let Some((decl, _)) = stepped(&scopes, step) else { continue };
            for inner in body.descendants().filter(|n| n.kind() == FOR_STMT) {
                let Some(inner_parts) = for_parts(inner) else { continue };
                let (Some(init), Some(inner_step)) = (inner_parts.init, inner_parts.step) else { continue };
                if stepped(&scopes, inner_step).is_none_or(|(d, _)| d != decl) {
                    continue;
                }
                let init = unparen(init);
                let assigns = init.kind() == ASSIGN_EXPR
                    && init.child_token(EQ).is_some()
                    && init.first_child().is_some_and(|t| refers_to(&scopes, unparen(t), decl));
                let fresh = init.children().nth(1).is_some_and(|v| !crate::facts::mentions(&scopes, v, decl));
                if !assigns || !fresh || leaves_after(inner, body) || !as_written(&scopes, outer) {
                    continue;
                }
                cx.report(
                    init,
                    format!(
                        "this inner loop starts `{}` over, the counter of the loop around it",
                        text(decl.name)
                    ),
                )
                .label(step, "the outer loop steps it here")
                .emit();
            }
        }
    }
}

/// Whether a jump out follows the inner loop in one of the blocks between it and the body
/// of the outer loop.
fn leaves_after(inner: tx0_syntax::SyntaxNode<'_>, body: tx0_syntax::SyntaxNode<'_>) -> bool {
    let jumps = [tx0_c::kind::RETURN_STMT, tx0_c::kind::BREAK_STMT, tx0_c::kind::GOTO_STMT];
    let mut node = inner;
    while node != body {
        let mut next = node.next_sibling();
        while let Some(sibling) = next {
            if jumps.contains(&sibling.kind()) {
                return true;
            }
            next = sibling.next_sibling();
        }
        let Some(parent) = node.parent() else { return false };
        node = parent;
    }
    false
}

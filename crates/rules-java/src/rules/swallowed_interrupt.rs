use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, CLASS_TYPE, METHOD_CALL, NAME_TOKENS, PARAM, THROW_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::type_child;
use crate::syntax::Call;

/// `catch (InterruptedException e) {}` loses the request to stop: catching the exception
/// clears the thread's interrupt status, so the code further up never learns of it and
/// keeps the thread running. Calling `Thread.currentThread().interrupt()` restores it, and
/// throwing passes it on.
///
/// Reported are `catch` clauses for `InterruptedException` whose block neither throws nor
/// calls a method named `interrupt`.
pub(crate) struct SwallowedInterrupt(RuleInfo);

impl SwallowedInterrupt {
    pub(crate) fn new() -> Self {
        Self(info(
            "swallowed-interrupt",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "an `InterruptedException` is caught and the interrupt is lost",
        ))
    }
}

impl Default for SwallowedInterrupt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwallowedInterrupt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM) else { continue };
            let Some(ty) = type_child(param) else { continue };
            let interrupted = std::iter::once(ty).chain(ty.children()).any(|t| {
                t.kind() == CLASS_TYPE
                    && t.tokens()
                        .filter(|k| NAME_TOKENS.contains(k.kind()))
                        .last()
                        .is_some_and(|n| n.text() == b"InterruptedException")
            });
            let Some(block) = clause.child(BLOCK) else { continue };
            if !interrupted || handles(block) {
                continue;
            }
            cx.report(ty, "the interrupt status is lost here")
                .note("catching `InterruptedException` clears it; `Thread.currentThread().interrupt()` restores it")
                .emit();
        }
    }
}

/// Whether a block throws or calls `interrupt`.
fn handles(block: SyntaxNode<'_>) -> bool {
    block.descendants().any(|n| {
        n.kind() == THROW_STMT
            || (n.kind() == METHOD_CALL && Call::of(n).is_some_and(|c| c.named("interrupt")))
    })
}

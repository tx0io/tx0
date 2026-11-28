use tx0_c::kind::{COMPOUND_STMT, EXPR_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::same_tokens;

/// `pthread_mutex_lock(&m); ... pthread_mutex_lock(&m);`: a normal mutex locked again by
/// the thread that holds it deadlocks, and an error-checking one fails. Usually an unlock
/// was lost when the code between was edited.
///
/// Both calls must be statements of the same block with the same argument, and nothing
/// between them may unlock, wait on a condition or call a function that is given the same
/// argument.
pub(crate) struct MutexLockedTwice(RuleInfo);

impl MutexLockedTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutex-locked-twice",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-764"],
            "a mutex is locked a second time in the same block without being unlocked in between",
        ))
    }
}

impl Default for MutexLockedTwice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutexLockedTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let locks = Calls::named(cx, &[b"pthread_mutex_lock", b"mtx_lock"]);
        if locks.len() < 2 {
            return;
        }
        for (i, second) in locks.iter().enumerate() {
            if !library_function(&scopes, second.name()) {
                continue;
            }
            let Some(stmt) = second.node.parent().filter(|p| p.kind() == EXPR_STMT) else { continue };
            let Some(block) = stmt.parent().filter(|p| p.kind() == COMPOUND_STMT) else { continue };
            let Some(arg) = second.arguments().and_then(|a| a.first().copied()) else { continue };
            let earlier = locks[..i].iter().rev().find(|first| {
                first.node.parent().is_some_and(|s| s.kind() == EXPR_STMT && s.parent() == Some(block))
                    && first.arguments().and_then(|a| a.first().copied()).is_some_and(|a| same_tokens(a, arg))
            });
            let Some(first) = earlier else { continue };
            let start = first.node.text_range().end;
            let end = second.node.text_range().start;
            // Anything between that is given the mutex may release it.
            let released = block.descendants().any(|n| {
                let r = n.text_range();
                r.start >= start
                    && r.end <= end
                    && (n.kind() == tx0_c::kind::CALL_EXPR
                        && n.descendants().any(|d| d != n && same_tokens(d, arg))
                        || n.kind() == tx0_c::kind::MACRO_STMT
                        || crate::syntax::is_directive(n.kind())
                        || [
                            tx0_c::kind::LABELED_STMT,
                            tx0_c::kind::RETURN_STMT,
                            tx0_c::kind::GOTO_STMT,
                            tx0_c::kind::BREAK_STMT,
                            tx0_c::kind::CONTINUE_STMT,
                        ]
                        .contains(&n.kind()))
            });
            if released {
                continue;
            }
            let shown = crate::syntax::one_line(cx, arg);
            cx.report(
                second.node,
                format!("`{shown}` is locked again without being unlocked since the last lock"),
            )
            .label(first.node, "locked here")
            .emit();
        }
    }
}

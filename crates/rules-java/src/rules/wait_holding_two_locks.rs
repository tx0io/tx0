use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{METHOD_DECL, SYNCHRONIZED_KW, SYNCHRONIZED_STMT};

use super::support::calls_named;
use crate::syntax::enclosing;

/// `wait()` releases only the monitor of the object it is called on. Inside a second
/// `synchronized`, the outer monitor stays locked while the thread waits, and a thread that
/// needs it to send the notification blocks: a deadlock, which CERT's rule LCK09-J
/// describes for blocking operations while holding a lock.
///
/// Reported is a call of `wait` inside two or more `synchronized` blocks or a
/// `synchronized` method and a block, in the same body.
pub(crate) struct WaitHoldingTwoLocks(RuleInfo);

impl WaitHoldingTwoLocks {
    pub(crate) fn new() -> Self {
        Self(info(
            "wait-holding-two-locks",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "wait() is called while two monitors are held, so the outer one stays locked while waiting",
        ))
    }
}

impl Default for WaitHoldingTwoLocks {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WaitHoldingTwoLocks {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["wait"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["wait"]) {
            if call.arg_count() > 2 {
                continue;
            }
            let held = enclosing(node)
                .filter(|a| {
                    a.kind() == SYNCHRONIZED_STMT
                        || (a.kind() == METHOD_DECL && crate::decl::has_modifier(*a, SYNCHRONIZED_KW))
                })
                .count();
            if held >= 2 {
                found.push((
                    node,
                    "`wait` releases only one of the monitors held here; the other stays locked",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

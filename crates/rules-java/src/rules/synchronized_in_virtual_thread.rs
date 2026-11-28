use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LAMBDA_EXPR, SYNCHRONIZED_STMT};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// Up to Java 23, a virtual thread that blocks inside a `synchronized` block cannot leave
/// its carrier thread, so a few such tasks can stall all others. A `ReentrantLock` does not
/// have this cost.
///
/// Reported is a `synchronized` block in a lambda passed to `Thread.startVirtualThread`, to
/// `start` or `unstarted` of `Thread.ofVirtual()`, or to `submit` or `execute` of an
/// executor made by `Executors.newVirtualThreadPerTaskExecutor()` in the same method.
pub(crate) struct SynchronizedInVirtualThread(RuleInfo);

impl SynchronizedInVirtualThread {
    pub(crate) fn new() -> Self {
        Self(info(
            "synchronized-in-virtual-thread",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a task given to a virtual thread holds a monitor with `synchronized`, which pins the virtual thread to its carrier on older runtimes",
        ))
    }
}

impl Default for SynchronizedInVirtualThread {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SynchronizedInVirtualThread {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["startVirtualThread", "start", "unstarted", "submit", "execute"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let virtual_target = if call.named("startVirtualThread") {
                receiver.kind() == tx0_java::kind::NAME_REF && receiver.text() == b"Thread"
            } else if call.named("submit") || call.named("execute") {
                let source = match super::facts::local_var(&scopes, receiver) {
                    Some(var) => super::support::initializer(var.node).map(unparen),
                    None => Some(receiver),
                };
                source.and_then(Call::of).is_some_and(|c| c.named("newVirtualThreadPerTaskExecutor"))
            } else {
                rooted_at_of_virtual(receiver)
            };
            if !virtual_target {
                continue;
            }
            for arg in call.arguments().map(unparen).filter(|a| a.kind() == LAMBDA_EXPR) {
                if let Some(block) = arg.descendants().find(|d| d.kind() == SYNCHRONIZED_STMT) {
                    found.push(block);
                }
            }
        }
        for block in found {
            let Some(keyword) = block.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "this monitor pins the virtual thread to its carrier while held",
            );
        }
    }
}

/// Whether an expression is a chain that starts at `Thread.ofVirtual()`.
fn rooted_at_of_virtual(expr: SyntaxNode<'_>) -> bool {
    let mut current = expr;
    while let Some(call) = Call::of(current) {
        let Some(receiver) = call.receiver.map(unparen) else { return false };
        if receiver.kind() == tx0_java::kind::NAME_REF && receiver.text() == b"Thread" {
            return call.named("ofVirtual");
        }
        current = receiver;
    }
    false
}

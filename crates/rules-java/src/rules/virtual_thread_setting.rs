use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// Virtual threads are always daemon threads, with a fixed priority, in a placeholder
/// group. `setDaemon(false)` on one throws `IllegalArgumentException`, `setPriority` is
/// ignored, and `getThreadGroup` returns a group that tells nothing.
///
/// Reported is a call of one of these on a thread made by `Thread.ofVirtual()` or
/// `Thread.startVirtualThread`, directly or through a local variable.
pub(crate) struct VirtualThreadSetting(RuleInfo);

impl VirtualThreadSetting {
    pub(crate) fn new() -> Self {
        Self(info(
            "virtual-thread-daemon-change",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a virtual thread is asked to change its daemon flag or priority, or for its group, which it rejects or ignores",
        ))
    }
}

impl Default for VirtualThreadSetting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VirtualThreadSetting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setDaemon", "setPriority", "getThreadGroup"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let source = match super::facts::local_var(&scopes, receiver) {
                Some(var) => super::support::initializer(var.node).map(unparen),
                None => Some(receiver),
            };
            if source.is_some_and(virtual_thread) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "virtual threads ignore or reject this setting").emit();
        }
    }
}

/// Whether an expression makes a virtual thread: a chain that starts at
/// `Thread.ofVirtual()`, or `Thread.startVirtualThread(...)`.
fn virtual_thread(expr: SyntaxNode<'_>) -> bool {
    let mut current = expr;
    while let Some(call) = Call::of(current) {
        let Some(receiver) = call.receiver.map(unparen) else { return false };
        if receiver.kind() == tx0_java::kind::NAME_REF && receiver.text() == b"Thread" {
            return call.named("ofVirtual") || call.named("startVirtualThread");
        }
        current = receiver;
    }
    false
}

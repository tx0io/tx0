use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;

/// `LinkedList.get(i)` walks the list to position `i`, so a loop that reads by index takes
/// time that grows with the square of the length. `size()` of `ConcurrentLinkedQueue` and
/// `ConcurrentLinkedDeque` counts every element, and may be stale when it returns.
///
/// Reported is `get` with one argument inside a loop on a variable declared as a
/// `LinkedList`, and `size()` on a variable declared as one of the concurrent queues.
pub(crate) struct LinearCollectionAccess(RuleInfo);

impl LinearCollectionAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "linear-collection-access",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a linked list is read by index in a loop, or a concurrent queue is asked for its size, which both walk the whole collection",
        ))
    }
}

impl Default for LinearCollectionAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LinearCollectionAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["get", "size"]) {
            let declared = call
                .receiver
                .and_then(|r| scopes.variable_of(r))
                .and_then(|v| v.ty)
                .and_then(crate::decl::simple_name);
            let Some(declared) = declared else { continue };
            if call.named("get")
                && call.arg_count() == 1
                && declared == b"LinkedList"
                && crate::syntax::in_loop(node)
            {
                found.push((node, "reading a linked list by index walks it from the start each time"));
            } else if call.named("size")
                && call.arg_count() == 0
                && matches!(declared, b"ConcurrentLinkedQueue" | b"ConcurrentLinkedDeque")
            {
                found.push((node, "the size of this concurrent queue is counted element by element"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

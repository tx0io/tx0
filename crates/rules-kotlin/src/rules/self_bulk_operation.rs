use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.removeAll(items)` empties the collection, `items.retainAll(items)` and
/// `items.containsAll(items)` do nothing but return a constant, and `items.addAll(items)`
/// doubles the elements, or for some collections throws `ConcurrentModificationException`
/// while it iterates over itself. Each is almost always a slip for another collection.
///
/// Reported when the receiver and the argument are the same name or chain of names, with
/// no call in them that could give a different collection each time.
pub(crate) struct SelfBulkOperation(RuleInfo);

impl SelfBulkOperation {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-bulk-operation",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a collection is passed to its own `addAll`, `removeAll`, `retainAll` or `containsAll`",
        ))
    }
}

impl Default for SelfBulkOperation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfBulkOperation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["addAll", "removeAll", "retainAll", "containsAll"]) {
            let Some(receiver) = call.receiver() else { continue };
            let [arg] = call.args()[..] else { continue };
            if call.node.child(tx0_kotlin::kind::ARG_LIST).is_none() || !call.lambdas().is_empty() {
                continue;
            }
            let receiver = unparen(receiver);
            let arg = unparen(arg);
            if may_vary(receiver) || !same_tokens(receiver, arg) {
                continue;
            }
            let name = call.name().unwrap_or("addAll");
            let what = match name {
                "removeAll" => "empties it",
                "retainAll" => "changes nothing",
                "containsAll" => "is always `true`",
                _ => "adds every element a second time",
            };
            cx.report(
                call.node,
                format!(
                    "`{}` passes the collection to its own `{name}`, which {what}",
                    cx.one_line(call.node)
                ),
            )
            .note("pass the other collection that was meant, or use `clear()` to empty it")
            .emit();
        }
    }
}

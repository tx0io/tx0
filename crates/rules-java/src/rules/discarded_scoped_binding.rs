use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::EXPR_STMT;

use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `ScopedValue.where(KEY, value)` binds nothing by itself: it returns a carrier whose
/// `run` or `call` runs code with the binding. As a statement of its own, the call has no
/// effect.
///
/// Reported is an expression statement that is a call of `where`, possibly chained, that
/// starts at `ScopedValue.where`.
pub(crate) struct DiscardedScopedBinding(RuleInfo);

impl DiscardedScopedBinding {
    pub(crate) fn new() -> Self {
        Self(info(
            "discarded-scoped-binding",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the binding returned by `ScopedValue.where` is dropped, so the value is never bound",
        ))
    }
}

impl Default for DiscardedScopedBinding {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedScopedBinding {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, _) in calls_named(cx, &["where"]) {
            if node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            let mut current = node;
            let mut rooted = false;
            while let Some(call) = Call::of(current) {
                if !call.named("where") {
                    break;
                }
                let Some(receiver) = call.receiver.map(unparen) else { break };
                if receiver.kind() == tx0_java::kind::NAME_REF && receiver.text() == b"ScopedValue" {
                    rooted = true;
                    break;
                }
                current = receiver;
            }
            if rooted {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this binding is dropped; `run` or `call` on it would apply it").emit();
        }
    }
}

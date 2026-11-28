use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, OBJECT_EXPR};

use super::info;
use crate::syntax::{arguments, callee, unparen};

/// React may batch state updates and apply them later, so `this.state` read while
/// computing an update can be older than the state the update is applied to, and an
/// increment gets lost. The updater form `this.setState(state => ...)` receives the
/// current state.
///
/// Reported are calls of `this.setState` whose first argument is an object literal that
/// reads `this.state`.
pub(crate) struct SetStateReadsState(RuleInfo);

impl SetStateReadsState {
    pub(crate) fn new() -> Self {
        Self(info(
            "set-state-reads-state",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`this.setState` computes the new state from `this.state`, which may be outdated",
        ))
    }
}

impl Default for SetStateReadsState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetStateReadsState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("setState") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee(call).is_none_or(|c| c.text() != b"this.setState") {
                continue;
            }
            let Some(object) =
                arguments(call).first().map(|a| unparen(*a)).filter(|a| a.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            if let Some(read) = object
                .descendants()
                .find(|n| n.kind() == tx0_ts::kind::MEMBER_EXPR && n.text() == b"this.state")
            {
                cx.report(
                    read,
                    "this reads `this.state` to compute an update, which may apply to a newer state",
                )
                .emit();
            }
        }
    }
}

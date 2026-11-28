use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee, unparen};

/// `waitFor` retries its callback until it passes. A snapshot inside it is compared, or
/// written, on every attempt, so a snapshot of an intermediate state can be recorded.
///
/// Reported are `toMatchSnapshot` and `toMatchInlineSnapshot` calls inside the callback of
/// `waitFor`.
pub(crate) struct SnapshotInWaitFor(RuleInfo);

impl SnapshotInWaitFor {
    pub(crate) fn new() -> Self {
        Self(info(
            "snapshot-in-wait-for",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a snapshot is taken inside a callback of `waitFor`, which may write it several times",
        ))
    }
}

impl Default for SnapshotInWaitFor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SnapshotInWaitFor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("waitFor") || !cx.text().contains("Snapshot") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee(call).is_none_or(|c| c.text() != b"waitFor") {
                continue;
            }
            let Some(callback) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            for inner in callback.descendants().filter(|n| n.kind() == CALL_EXPR) {
                if matches!(
                    crate::syntax::callee_name(inner),
                    Some("toMatchSnapshot" | "toMatchInlineSnapshot")
                ) {
                    cx.report(inner, "this snapshot is taken on every retry of `waitFor`").emit();
                }
            }
        }
    }
}

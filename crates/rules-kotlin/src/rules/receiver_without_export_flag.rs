use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Since Android 14, an app targeting it has to pass `RECEIVER_EXPORTED` or
/// `RECEIVER_NOT_EXPORTED` when it registers a receiver for broadcasts that are not system
/// broadcasts, and gets a `SecurityException` otherwise. Without the flag on older versions
/// the receiver is exported, so any app can send it intents.
pub(crate) struct ReceiverWithoutExportFlag(RuleInfo);

impl ReceiverWithoutExportFlag {
    pub(crate) fn new() -> Self {
        Self(info(
            "receiver-without-export-flag",
            Tier::Recommended,
            Level::Warning,
            &["security", "android", "cwe-925"],
            "a broadcast receiver is registered without saying whether other apps may send to it",
        ))
    }
}

impl Default for ReceiverWithoutExportFlag {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReceiverWithoutExportFlag {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("registerReceiver") || call.arg_count() != 2 {
                continue;
            }
            if call.receiver().is_some_and(|r| {
                text(r).contains("LocalBroadcastManager") || text(r).contains("localBroadcast")
            }) {
                continue;
            }
            cx.report(
                call.callee,
                "the receiver is registered without `RECEIVER_EXPORTED` or `RECEIVER_NOT_EXPORTED`",
            )
            .note("pass the flag, for example with `ContextCompat.registerReceiver`")
            .emit();
        }
    }
}

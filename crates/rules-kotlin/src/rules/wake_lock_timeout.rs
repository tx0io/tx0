use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `wakeLock.acquire()` keeps the device awake until `release()` runs; if an exception or an
/// early return skips the release, the device never sleeps. `acquire(timeout)` bounds the
/// damage.
pub(crate) struct WakeLockTimeout(RuleInfo);

impl WakeLockTimeout {
    pub(crate) fn new() -> Self {
        Self(info(
            "wake-lock-without-timeout",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android"],
            "a wake lock is acquired without a timeout, so a missed release drains the battery",
        ))
    }
}

impl Default for WakeLockTimeout {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WakeLockTimeout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("acquire") || call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            if !text(receiver).to_ascii_lowercase().contains("wakelock") {
                continue;
            }
            cx.report(call.callee, "the wake lock is held until released, with no timeout")
                .note("pass a timeout to `acquire`")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `SharedPreferences.Editor.commit()` writes synchronously and returns whether it worked.
/// When the result is not looked at, `apply()` does the same write in the background
/// without blocking the thread, which is often the main thread.
pub(crate) struct PreferencesCommit(RuleInfo);

impl PreferencesCommit {
    pub(crate) fn new() -> Self {
        Self(info(
            "preferences-commit-unused-result",
            Tier::Strict,
            Level::Warning,
            &["performance", "android"],
            "preference changes are saved with `commit()` whose result is ignored, which writes to disk on the calling thread",
        ))
    }
}

impl Default for PreferencesCommit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PreferencesCommit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("commit") || call.arg_count() != 0 || !call.is_statement() {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let editing = std::iter::once(receiver).chain(receiver.descendants()).any(|n| {
                Call::of(n).is_some_and(|c| {
                    matches!(
                        c.name(),
                        Some(
                            "edit"
                                | "putString"
                                | "putInt"
                                | "putBoolean"
                                | "putLong"
                                | "putFloat"
                                | "remove"
                                | "clear"
                        )
                    )
                })
            });
            if !editing {
                continue;
            }
            cx.report(call.callee, "`commit()` blocks for a disk write whose result is ignored")
                .note("use `apply()`")
                .emit();
        }
    }
}

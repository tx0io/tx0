use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, only_argument, qualified};

use super::info;

/// `os.environ` is a mapping whose writes go to the process environment, and `copy.copy`
/// of it keeps that behaviour: setting a key in the copy changes the environment of the
/// process and of every child it starts. `os.environ.copy()` or `dict(os.environ)` returns
/// a plain dict that can be changed freely.
pub(crate) struct EnvironCopyStillLive(RuleInfo);

impl EnvironCopyStillLive {
    pub(crate) fn new() -> Self {
        Self(info(
            "environ-copy-still-live",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`copy.copy(os.environ)` makes an object that still changes the real environment",
        ))
    }
}

impl Default for EnvironCopyStillLive {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnvironCopyStillLive {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["copy.copy"]) {
            let Some(arg) = only_argument(call).filter(|a| a.text().ends_with(b"environ")) else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            if qualified(scopes, arg).as_deref() == Some("os.environ") {
                cx.report(
                    call,
                    "the copy still writes to the real environment; `os.environ.copy()` returns a plain dict",
                )
                .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, FLOAT, INT, LITERAL};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::unparen;

use super::info;

/// `await trio.sleep(10**9)` or `anyio.sleep(86400)` is a way of saying "wait until cancelled";
/// `trio.sleep_forever()` and `anyio.sleep_forever()` say it directly and never wake up by
/// accident.
pub(crate) struct LongSleepInsteadOfForever(RuleInfo);

impl LongSleepInsteadOfForever {
    pub(crate) fn new() -> Self {
        Self(info(
            "long-sleep-instead-of-forever",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a Trio or AnyIO task sleeps for a day or more to wait indefinitely, where `sleep_forever` says so",
        ))
    }
}

impl Default for LongSleepInsteadOfForever {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongSleepInsteadOfForever {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("sleep(") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["trio.sleep", "anyio.sleep"]) {
            let Some(duration) = Args::of(call).and_then(|a| a.positional.first().copied()).map(unparen)
            else {
                continue;
            };
            let long = match duration.kind() {
                k if k == LITERAL
                    && duration.first_token().is_some_and(|t| t.kind() == INT || t.kind() == FLOAT) =>
                {
                    String::from_utf8_lossy(duration.text())
                        .replace('_', "")
                        .parse::<f64>()
                        .is_ok_and(|v| v >= 86_400.0)
                }
                k if k == BINARY_EXPR => duration.text().windows(2).any(|w| w == b"**"),
                _ => false,
            };
            if long {
                cx.report(duration, "`sleep_forever()` waits until cancelled without a made-up duration")
                    .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};
use crate::scope::Scopes;

/// Output written with `console.log` and its siblings goes wherever the environment sends
/// it, without levels, structure or a way to turn it off, and calls left over from
/// debugging end up in production. A logger, or removing the call, keeps output
/// deliberate.
///
/// Reported are calls of `log`, `debug`, `info`, `trace`, `dir` and `table` on the global
/// `console`. `console.warn` and `console.error`, which report problems, are left alone.
pub(crate) struct ConsoleCall(RuleInfo);

impl ConsoleCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "console-call",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`console.log` or a sibling writes output directly",
        ))
    }
}

impl Default for ConsoleCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsoleCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
            .tokens(&["log", "debug", "info", "trace", "dir", "table"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["log", "debug", "info", "trace", "dir", "table"]) {
            if calls::receiver(call).is_none_or(|r| scopes.global(r) != Some("console")) {
                continue;
            }
            let Some(callee) = calls::callee(call) else { continue };
            let name = String::from_utf8_lossy(calls::name(call).unwrap_or_default()).into_owned();
            cx.report(callee, format!("`console.{name}` writes output directly")).emit();
        }
    }
}

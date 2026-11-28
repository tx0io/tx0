use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::MEMBER_ACCESS;
use tx0_rule::{Context, Rule};

use super::info;

/// Local time repeats an hour every autumn and skips one every spring, and depends on the
/// machine's time zone. Timestamps that are stored, compared or sent elsewhere are safer in
/// UTC, `DateTime.UtcNow` or `DateTimeOffset.UtcNow`; durations are measured best with
/// `Stopwatch`.
pub(crate) struct LocalClockRead(RuleInfo);

impl LocalClockRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-clock-read",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`DateTime.Now` is read, the local time, which jumps with daylight saving time and differs between servers",
        ))
    }
}

impl Default for LocalClockRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalClockRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["DateTime.Now"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            if access.text() == b"DateTime.Now" || access.text() == b"System.DateTime.Now" {
                cx.report(access, "`DateTime.Now` reads the local time").note("use `DateTime.UtcNow`").emit();
            }
        }
    }
}

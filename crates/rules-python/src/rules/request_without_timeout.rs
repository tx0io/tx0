use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};

/// `requests.get(url)`: `requests` waits for an answer without a time limit unless it is
/// given one, so a server that stops answering stalls the program, a thread or a worker
/// for good (CWE-400). `timeout=` sets how long to wait.
///
/// Calls that pass `**kwargs`, which may hold a timeout, are left alone, and so is an
/// explicit `timeout=None`, which says the wait is meant.
pub(crate) struct RequestWithoutTimeout(RuleInfo);

impl RequestWithoutTimeout {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-without-timeout",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-400"],
            "an HTTP request with `requests` has no timeout",
        ))
    }
}

impl Default for RequestWithoutTimeout {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: &[&str] = &[
    "requests.get",
    "requests.post",
    "requests.put",
    "requests.patch",
    "requests.delete",
    "requests.head",
    "requests.options",
    "requests.request",
];

impl Rule for RequestWithoutTimeout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, FUNCTIONS) {
            let Some(args) = Args::of(call) else { continue };
            if args.unpacked || args.keyword("timeout").is_some() {
                continue;
            }
            cx.report(call, format!("`{name}` waits for the server without a time limit"))
                .note("pass `timeout=` so that a server that stops answering cannot stall the program")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;

/// `request.getRequestedSessionId()` returns the session id the client claims, whether or
/// not it is valid; the servlet documentation says so. Using it to look up or decide
/// anything trusts input the client controls (CWE-807). `getSession()` returns the session
/// the container validated.
///
/// Reported is a call of `getRequestedSessionId`.
pub(crate) struct RequestedSessionId(RuleInfo);

impl RequestedSessionId {
    pub(crate) fn new() -> Self {
        Self(info(
            "requested-session-id",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-807"],
            "the session id that the client sent is read and may be trusted",
        ))
    }
}

impl Default for RequestedSessionId {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestedSessionId {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["getRequestedSessionId"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getRequestedSessionId"]) {
            if call.arg_count() == 0 && call.receiver.is_some() {
                found.push((node, "this is the session id the client claims, not one the container checked"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::calls;

/// `unserialize($_COOKIE['cart'])`: unserializing what the request sent lets the sender
/// create objects of any loaded class, whose magic methods then run with values of their
/// choice. Use `json_decode` for data from outside.
pub(crate) struct UnserializeFromRequest(RuleInfo);

impl UnserializeFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "unserialize-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-502"],
            "request input is unserialized",
        ))
    }
}

impl Rule for UnserializeFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sinks: Vec<_> = calls(cx)
            .filter(|c| matches!(c.name(), "unserialize" | "maybe_unserialize"))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for (call, arg) in sinks {
            report_input(
                cx,
                call,
                arg,
                "the unserialized data",
                "decode data from outside with `json_decode`",
            );
        }
    }
}

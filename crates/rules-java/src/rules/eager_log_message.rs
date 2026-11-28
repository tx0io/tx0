use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{built_string, calls_named};

/// `log.debug("loaded " + items)` builds the string, calling `toString` on `items`, even
/// when debug logging is off and the message is thrown away. The placeholder form,
/// `log.debug("loaded {}", items)`, defers that work until the message is written.
///
/// Reported is a call of `trace`, `debug` or `info` on a receiver named like a logger
/// whose first argument concatenates a literal with something that is not a constant.
pub(crate) struct EagerLogMessage(RuleInfo);

impl EagerLogMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "eager-log-message",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a log message is built with + before the logger checks whether the level is enabled",
        ))
    }
}

impl Default for EagerLogMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EagerLogMessage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["trace", "debug", "info"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["trace", "debug", "info"]) {
            let Some(receiver) = call.receiver else { continue };
            let name = receiver.text().to_ascii_lowercase();
            if !(name == b"log" || name == b"logger" || name.ends_with(b"logger") || name.ends_with(b".log"))
            {
                continue;
            }
            let Some(first) = call.arguments().next() else { continue };
            if first.kind() == tx0_java::kind::BINARY_EXPR && built_string(first) {
                found.push((
                    first,
                    "this message is built even when the level is off; a placeholder defers it",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

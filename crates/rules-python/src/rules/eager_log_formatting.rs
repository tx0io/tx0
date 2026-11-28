use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, CALL_EXPR, FSTRING, PERCENT, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::api::{arguments, method_call, qualified};
use crate::scope::Scopes;

use super::info;

/// `logger.debug(f"state {state}")` builds the string on every call, also when debug
/// messages are turned off, and log handlers that group messages by their template see a
/// different message each time. `logger.debug("state %s", state)` leaves the formatting to
/// the logger, which does it only for messages it emits. Reported are calls of `debug`,
/// `info`, `warning`, `error`, `critical` and `exception` on loggers whose message is an
/// f-string, a `%` formatting or a `.format` call.
pub(crate) struct EagerLogFormatting(RuleInfo);

impl EagerLogFormatting {
    pub(crate) fn new() -> Self {
        Self(info(
            "eager-log-formatting",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a log message is formatted before the call, even when the level is turned off",
        ))
    }
}

impl Default for EagerLogFormatting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EagerLogFormatting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            if !matches!(method, b"debug" | b"info" | b"warning" | b"error" | b"critical" | b"exception") {
                continue;
            }
            let Some(message) = arguments(call).first().copied() else { continue };
            let how = if message.kind() == STRING_LIT && message.child(FSTRING).is_some() {
                "an f-string"
            } else if message.kind() == BINARY_EXPR
                && message.child_tokens().any(|t| t.kind() == PERCENT)
                && message.first_child().is_some_and(|l| l.kind() == STRING_LIT)
            {
                "`%`"
            } else if method_call(message).is_some_and(|(r, m)| m == b"format" && r.kind() == STRING_LIT) {
                "`format`"
            } else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if is_logger(scopes, receiver) {
                cx.report(
                    message,
                    format!("the message is formatted with {how} before the logger knows whether to emit it"),
                )
                .emit();
            }
        }
    }
}

/// Whether an expression looks like a logger: the `logging` module, or a name or attribute
/// whose last part contains `log`, such as `logger`, `log` or `self._logger`.
fn is_logger(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> bool {
    if qualified(scopes, receiver).as_deref() == Some("logging") {
        return true;
    }
    let text = receiver.text();
    let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
    last.to_ascii_lowercase().windows(3).any(|w| w == b"log") && !last.eq_ignore_ascii_case(b"warnings")
}

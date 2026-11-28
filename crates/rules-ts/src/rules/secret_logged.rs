use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR, NAME_REF};

use super::info;
use crate::syntax::{arguments, callee, member, unparen};

/// Logs are kept for a long time, copied to other systems and read by many people. A
/// password or token written there is exposed to all of them.
///
/// Reported are arguments of `console` methods and of `log`, `info`, `debug`, `warn`, `error`
/// and `trace` calls on a `logger` or `log` object that are a variable or property whose
/// name says it holds a password, secret, token, API key, private key or card number.
pub(crate) struct SecretLogged(RuleInfo);

impl SecretLogged {
    pub(crate) fn new() -> Self {
        Self(info(
            "secret-logged",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a password, token or other secret is written to a log",
        ))
    }
}

impl Default for SecretLogged {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecretLogged {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("console.") && !text.contains("log") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method)) = callee(call).and_then(member) else { continue };
            if !matches!(method, "log" | "info" | "debug" | "warn" | "error" | "trace") {
                continue;
            }
            if !matches!(object.text(), b"console" | b"logger" | b"log" | b"this.logger" | b"this.log") {
                continue;
            }
            for arg in arguments(call) {
                let arg = unparen(arg);
                let name = match arg.kind() {
                    k if k == NAME_REF => arg.text(),
                    k if k == MEMBER_EXPR => arg.last_token().map_or(&b""[..], |t| t.text()),
                    _ => continue,
                };
                let lower = String::from_utf8_lossy(name).to_ascii_lowercase();
                let secret = [
                    "password",
                    "passwd",
                    "secret",
                    "token",
                    "apikey",
                    "api_key",
                    "privatekey",
                    "private_key",
                    "creditcard",
                    "cardnumber",
                ]
                .iter()
                .any(|s| lower.contains(s));
                let harmless = ["length", "count", "expir", "type", "name", "url", "path", "id"]
                    .iter()
                    .any(|s| lower.ends_with(s));
                if secret && !harmless {
                    cx.report(
                        arg,
                        format!(
                            "`{}` holds a secret, which this writes to the log",
                            String::from_utf8_lossy(name)
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}

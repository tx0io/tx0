use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Logs are kept, shipped and read by more people than the data they describe. A password or
/// token written to them is exposed to all of those. Reported for calls of Android's `Log`
/// and of the usual logger methods whose arguments name a variable called like a secret.
pub(crate) struct SecretInLog(RuleInfo);

impl SecretInLog {
    pub(crate) fn new() -> Self {
        Self(info(
            "secret-written-to-log",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-532"],
            "a password, token or secret is written to a log",
        ))
    }
}

impl Default for SecretInLog {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecretInLog {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            let logs = match name {
                "v" | "d" | "i" | "w" | "e" | "wtf" => {
                    call.receiver().is_some_and(|r| names(r, "Log") || names(r, "Timber"))
                }
                "trace" | "debug" | "info" | "warn" | "error" => {
                    call.receiver().is_some_and(|r| text(r).to_ascii_lowercase().contains("log"))
                }
                _ => false,
            };
            if !logs {
                continue;
            }
            let secret = call
                .args()
                .into_iter()
                .flat_map(|a| std::iter::once(a).chain(a.descendants()))
                .find(|n| n.kind() == NAME_REF && secret_name(text(*n)));
            let Some(secret) = secret else { continue };
            cx.report(secret, format!("`{}` is written to the log", text(secret)))
                .note("leave secrets out of log messages, or mask them")
                .emit();
        }
    }
}

/// Whether a variable name says that it holds a secret.
fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["password", "passwd", "secret", "token", "apikey", "privatekey", "credential"]
        .iter()
        .any(|w| lower.ends_with(w))
        && !["response", "result", "error", "count", "expired", "invalid"].iter().any(|w| lower.contains(w))
        && !lower.ends_with("length")
        && !lower.ends_with("type")
        && !lower.ends_with("id")
        && !lower.starts_with("has")
        && !lower.starts_with("is")
}

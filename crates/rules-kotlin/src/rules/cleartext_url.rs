use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `URL("http://api.example.com/login")` sends the request and the answer in clear text, which
/// anyone on the path can read and change. HTTPS protects them. Local addresses are left alone.
pub(crate) struct CleartextUrl(RuleInfo);

impl CleartextUrl {
    pub(crate) fn new() -> Self {
        Self(info(
            "cleartext-http-url",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-319"],
            "a connection goes to an `http://` URL, unencrypted",
        ))
    }
}

impl Default for CleartextUrl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CleartextUrl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || !matches!(call.name(), Some("URL" | "URI")) {
                continue;
            }
            let Some(arg) = call.args().first().copied() else { continue };
            let Some(url) = string_value(unparen(arg)) else { continue };
            let Some(rest) = url.strip_prefix("http://") else { continue };
            let host = rest.split(['/', ':', '?']).next().unwrap_or("");
            if host.is_empty()
                || matches!(host, "localhost" | "127.0.0.1" | "0.0.0.0" | "10.0.2.2" | "[::1]")
                || [".local", ".test"]
                    .iter()
                    .any(|s| host.rsplit_once('.').is_some_and(|(_, tld)| s[1..] == *tld))
            {
                continue;
            }
            cx.report(arg, format!("`{host}` is reached over unencrypted HTTP"))
                .note("use `https://`")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, receiver_is, string_value};
use crate::scope::Scopes;

/// `SSLContext.getInstance("TLSv1")` or `socket.setEnabledProtocols(new String[] {"SSLv3"})`
/// lets connections use SSL 3.0, TLS 1.0 or TLS 1.1. These versions have known attacks and
/// are switched off in current JDKs and browsers. `"TLS"` asks for the best version both
/// sides support and is fine, and so is `"SSL"`, which the JDK treats the same way.
pub(crate) struct OldTls(RuleInfo);

impl OldTls {
    pub(crate) fn new() -> Self {
        Self(info(
            "old-tls-version",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-327"],
            "a connection is allowed to use SSL or TLS 1.0 or 1.1",
        ))
    }
}

impl Default for OldTls {
    fn default() -> Self {
        Self::new()
    }
}

const OLD: [&str; 4] = ["SSLv2", "SSLv3", "TLSv1", "TLSv1.1"];

impl Rule for OldTls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getInstance"]) {
            if !receiver_is(&scopes, &call, "SSLContext") {
                continue;
            }
            if let Some(name) =
                call.arguments().next().and_then(string_value).filter(|n| OLD.contains(&n.as_str()))
            {
                found.push((node, name));
            }
        }
        for (node, call) in calls_named(cx, &["setEnabledProtocols", "setProtocols"]) {
            let old = call
                .args
                .descendants()
                .filter(|d| d.kind() == LITERAL)
                .filter_map(string_value)
                .find(|n| OLD.contains(&n.as_str()));
            if let Some(name) = old {
                found.push((node, name));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, name) in found {
            cx.report(node, format!("`{name}` is an outdated protocol version"))
                .note("TLS 1.2 and 1.3 are the versions without known practical attacks")
                .emit();
        }
    }
}

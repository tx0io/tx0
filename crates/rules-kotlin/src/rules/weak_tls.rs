use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `SSLContext.getInstance("SSL")`, `"SSLv3"`, `"TLSv1"` and `"TLSv1.1"` ask for protocols with
/// known attacks, which servers and clients have dropped. `"TLS"` or `"TLSv1.3"` lets the
/// strongest shared version win.
pub(crate) struct WeakTls(RuleInfo);

impl WeakTls {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-tls-version",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "a TLS context is created for SSL or TLS 1.0 or 1.1, which are broken",
        ))
    }
}

impl Default for WeakTls {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakTls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("getInstance") || !call.receiver().is_some_and(|r| names(r, "SSLContext"))
            {
                continue;
            }
            let Some(arg) = call.args().first().copied() else { continue };
            let Some(protocol) = string_value(unparen(arg)) else { continue };
            if !matches!(protocol, "SSL" | "SSLv2" | "SSLv3" | "TLSv1" | "TLSv1.1") {
                continue;
            }
            cx.report(arg, format!("`{protocol}` is a broken protocol version"))
                .note("use \"TLS\" or \"TLSv1.3\"")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A `X509TrustManager` whose `checkServerTrusted` does nothing accepts any certificate, so
/// anyone on the network path can impersonate the server and read or change the traffic.
pub(crate) struct TrustAllCertificates(RuleInfo);

impl TrustAllCertificates {
    pub(crate) fn new() -> Self {
        Self(info(
            "trust-all-certificates",
            Tier::Default,
            Level::Error,
            &["security", "cwe-295"],
            "a trust manager accepts every certificate, which turns off TLS server authentication",
        ))
    }
}

impl Default for TrustAllCertificates {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrustAllCertificates {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !matches!(name_of(decl), Some("checkServerTrusted" | "checkClientTrusted"))
                || !has_modifier(decl, OVERRIDE_KW)
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let empty = match body.kind() {
                BLOCK => body.first_child().is_none(),
                _ => names(body, "Unit"),
            };
            if !empty {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, format!("`{}` accepts every certificate", text(at)))
                .note("validate the chain, or use the platform's default trust manager")
                .emit();
        }
    }
}

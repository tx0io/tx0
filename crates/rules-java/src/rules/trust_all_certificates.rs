use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, METHOD_DECL, NAME, PARAM, PARAM_LIST, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::name_of;

/// A trust manager whose `checkServerTrusted` does nothing accepts every certificate, so
/// anyone between the client and the server can read and change the traffic. The method is
/// meant to throw `CertificateException` for a chain it does not trust.
///
/// Both `checkServerTrusted` and `checkClientTrusted` are reported when their body is empty
/// or only returns, comments or not.
pub(crate) struct TrustAllCertificates(RuleInfo);

impl TrustAllCertificates {
    pub(crate) fn new() -> Self {
        Self(info(
            "trust-all-certificates",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "a trust manager accepts every certificate chain without checking it",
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
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(name) = name_of(method) else { continue };
            if name != "checkServerTrusted" && name != "checkClientTrusted" {
                continue;
            }
            let params =
                method.child(PARAM_LIST).map_or(0, |p| p.children().filter(|c| c.kind() == PARAM).count());
            let Some(body) = method.child(BLOCK) else { continue };
            let accepts = body.children().all(|s| s.kind() == RETURN_STMT && s.first_child().is_none());
            if (2..=3).contains(&params) && accepts {
                found.push((method, name.to_owned()));
            }
        }
        for (method, name) in found {
            let at = method.child(NAME).unwrap_or(method);
            cx.report(at, format!("`{name}` accepts every certificate chain"))
                .note("throwing `CertificateException` for an untrusted chain is what keeps connections private")
                .emit();
        }
    }
}

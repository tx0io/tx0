use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{KEYED_ELEMENT, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::unparen;

/// `&tls.Config{Renegotiation: tls.RenegotiateFreelyAsClient}`: the client accepts any
/// number of renegotiations from the server, a feature with a history of attacks that
/// TLS 1.3 removed. Renegotiation stays off unless a server that needs it, once, is
/// talked to.
///
/// Reported is the field `Renegotiation` set to `tls.RenegotiateFreelyAsClient`.
pub(crate) struct TlsRenegotiation(RuleInfo);

impl TlsRenegotiation {
    pub(crate) fn new() -> Self {
        Self(info(
            "tls-renegotiation",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "a TLS client accepts renegotiation from the server any number of times",
        ))
    }
}

impl Default for TlsRenegotiation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TlsRenegotiation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/tls") || !cx.text().contains("RenegotiateFreelyAsClient") {
            return;
        }
        let scopes = Scopes::of(cx);
        for element in cx.nodes_of(KEYED_ELEMENT) {
            let Some(value) = element.children().nth(1).map(unparen) else { continue };
            if value.kind() == SELECTOR_EXPR
                && scopes.imported(value) == Some((b"crypto/tls", b"RenegotiateFreelyAsClient"))
            {
                cx.report(value, "renegotiation is accepted any number of times")
                    .note("leave renegotiation off, or allow it once")
                    .emit();
            }
        }
    }
}

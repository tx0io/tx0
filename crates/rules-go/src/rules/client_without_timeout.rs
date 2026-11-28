use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{COMPOSITE_LIT, KEYED_ELEMENT, LITERAL_VALUE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};

/// `client := &http.Client{Transport: t}`: a client without a `Timeout` waits for a
/// response as long as the server takes, so a stalled server blocks the caller forever
/// unless every request carries a context with a deadline. Setting `Timeout` bounds the
/// whole exchange, including reading the body.
///
/// Reported is a composite literal of `http.Client`, resolved through the imports, that
/// has no `Timeout` field and does not list its fields by position.
pub(crate) struct ClientWithoutTimeout(RuleInfo);

impl ClientWithoutTimeout {
    pub(crate) fn new() -> Self {
        Self(info(
            "client-without-timeout",
            Tier::Recommended,
            Level::Warning,
            &["bug", "reliability"],
            "an HTTP client is made without a timeout",
        ))
    }
}

impl Default for ClientWithoutTimeout {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClientWithoutTimeout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") || !cx.text().contains("Client{") {
            return;
        }
        let scopes = Scopes::of(cx);
        for literal in cx.nodes_of(COMPOSITE_LIT) {
            let Some(ty) = literal.first_child() else { continue };
            if scopes.imported(ty) != Some((b"net/http", b"Client")) {
                continue;
            }
            let Some(value) = literal.child(LITERAL_VALUE) else { continue };
            let elements: Vec<_> = value.children().collect();
            if elements.iter().any(|e| e.kind() != KEYED_ELEMENT) {
                continue;
            }
            let timeout = elements.iter().any(|e| e.first_child().is_some_and(|k| k.text() == b"Timeout"));
            if !timeout {
                cx.report(ty, "the client has no `Timeout` and waits for a response forever")
                    .note("set `Timeout` to bound each request")
                    .emit();
            }
        }
    }
}

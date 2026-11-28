use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EQ, EXPR_LIST, IDENT, KEYED_ELEMENT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::unparen;

/// `tls.Config{MinVersion: tls.VersionTLS10}`: TLS 1.0 and 1.1 are deprecated by RFC 8996
/// and SSL 3.0 is broken, so a peer that offers only those is accepted with weak ciphers
/// and known attacks. Go's default minimum for clients and servers is TLS 1.2, so leaving
/// `MinVersion` out is usually right.
///
/// Reported are `MinVersion` and `MaxVersion` set to `VersionSSL30`, `VersionTLS10` or
/// `VersionTLS11` of `crypto/tls`, resolved through the imports, in a composite literal or
/// an assignment to a field of that name.
pub(crate) struct OldTlsVersion(RuleInfo);

impl OldTlsVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "old-tls-version",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-326"],
            "a TLS configuration allows SSL 3.0, TLS 1.0 or TLS 1.1",
        ))
    }
}

impl Default for OldTlsVersion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OldTlsVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[KEYED_ELEMENT, ASSIGN_STMT]).imports(&["crypto/tls"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"crypto/tls") {
            return;
        }
        let scopes = Scopes::of(cx);
        let old = |e: SyntaxNode<'_>| match scopes.imported(unparen(e)) {
            Some((b"crypto/tls", b"VersionSSL30")) => Some("SSL 3.0"),
            Some((b"crypto/tls", b"VersionTLS10")) => Some("TLS 1.0"),
            Some((b"crypto/tls", b"VersionTLS11")) => Some("TLS 1.1"),
            _ => None,
        };
        let mut found = Vec::new();
        for element in cx.nodes_of(KEYED_ELEMENT) {
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            let field = key.kind() == NAME && matches!(key.text(), b"MinVersion" | b"MaxVersion");
            if let Some(version) = old(value).filter(|_| field) {
                found.push((value, version));
            }
        }
        for assign in cx.nodes_of(ASSIGN_STMT) {
            if assign.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<_> = assign.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            for (target, value) in targets.children().zip(values.children()) {
                let field = target.kind() == SELECTOR_EXPR
                    && target
                        .child_token(IDENT)
                        .is_some_and(|t| matches!(t.text(), b"MinVersion" | b"MaxVersion"));
                if let Some(version) = old(value).filter(|_| field) {
                    found.push((value, version));
                }
            }
        }
        for (node, version) in found {
            cx.report(node, format!("{version} is deprecated and weak"))
                .note("require TLS 1.2 or later, which is Go's default")
                .emit();
        }
    }
}

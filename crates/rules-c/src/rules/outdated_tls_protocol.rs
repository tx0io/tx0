use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `SSLv3_method()`, `TLSv1_client_method()` or `SSL_CTX_set_min_proto_version(ctx,
/// TLS1_VERSION)`: SSL 3.0, TLS 1.0 and TLS 1.1 have known attacks and are deprecated;
/// `TLS_method()` with a minimum of TLS 1.2 negotiates a safe version.
///
/// Only files that include an OpenSSL header count.
pub(crate) struct OutdatedTlsProtocol(RuleInfo);

impl OutdatedTlsProtocol {
    pub(crate) fn new() -> Self {
        Self(info(
            "outdated-tls-protocol",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "an SSL or TLS method or minimum version older than TLS 1.2 is selected",
        ))
    }
}

impl Default for OutdatedTlsProtocol {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutdatedTlsProtocol {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !cx.nodes_of(tx0_c::kind::INCLUDE_DIRECTIVE).any(|d| cx.text_of(d).contains("openssl/")) {
            return;
        }
        for call in Calls::prefixed(cx, &[b"SSLv2_", b"SSLv3_", b"TLSv1_", b"SSLv23_"]) {
            let name = call.name();
            let old = METHODS.contains(&name);
            if !old || !library_function(&scopes, name) || crate::syntax::recovered(call.node) {
                continue;
            }
            let shown = String::from_utf8_lossy(name).into_owned();
            cx.report(call.node, format!("`{shown}` selects a protocol version older than TLS 1.2")).emit();
        }
        for call in Calls::named(cx, &[b"SSL_CTX_set_min_proto_version", b"SSL_set_min_proto_version"]) {
            let Some(args) = call.arguments() else { continue };
            let Some(version) = args.get(1) else { continue };
            let text = version.text();
            if ![&b"SSL3_VERSION"[..], b"TLS1_VERSION", b"TLS1_1_VERSION"].contains(&text)
                || !as_written(&scopes, call.node)
            {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            cx.report(*version, format!("`{shown}` allows a protocol version older than TLS 1.2")).emit();
        }
    }
}

const METHODS: &[&[u8]] = &[
    b"SSLv2_method",
    b"SSLv2_client_method",
    b"SSLv2_server_method",
    b"SSLv3_method",
    b"SSLv3_client_method",
    b"SSLv3_server_method",
    b"TLSv1_method",
    b"TLSv1_client_method",
    b"TLSv1_server_method",
    b"TLSv1_1_method",
    b"TLSv1_1_client_method",
    b"TLSv1_1_server_method",
];

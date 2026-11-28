use tx0_c::kind::NAME_REF;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `SSL_CTX_set_verify(ctx, SSL_VERIFY_NONE, NULL)` or
/// `curl_easy_setopt(h, CURLOPT_SSL_VERIFYPEER, 0L)`: the connection is encrypted but the
/// peer is not checked, so anyone on the path can pose as the server.
pub(crate) struct TlsVerificationDisabled(RuleInfo);

impl TlsVerificationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "tls-verification-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "the verification of TLS certificates is turned off",
        ))
    }
}

impl Default for TlsVerificationDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TlsVerificationDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&[
            "SSL_CTX_set_verify",
            "SSL_set_verify",
            "curl_easy_setopt",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"SSL_CTX_set_verify", b"SSL_set_verify", b"curl_easy_setopt"]) {
            if scopes.mentions(call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let off = if call.name() == b"curl_easy_setopt" {
                let option = args.get(1).map(|a| unparen(*a));
                let checked = option.is_some_and(|o| {
                    o.kind() == NAME_REF
                        && [
                            &b"CURLOPT_SSL_VERIFYPEER"[..],
                            b"CURLOPT_SSL_VERIFYHOST",
                            b"CURLOPT_PROXY_SSL_VERIFYPEER",
                            b"CURLOPT_PROXY_SSL_VERIFYHOST",
                        ]
                        .contains(&o.text())
                });
                checked && args.get(2).is_some_and(|v| constant(*v) == Some(0) || v.text() == b"FALSE")
            } else {
                args.get(1).is_some_and(|m| unparen(*m).text() == b"SSL_VERIFY_NONE")
            };
            if !off || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.node, "this turns off the verification of the peer's certificate")
                .note("without it, anyone on the network path can pose as the server")
                .emit();
        }
    }
}

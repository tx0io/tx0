use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::{MethodCall, bool_literal, ends_with, path_text, text, unparen};

declare! {
    /// `danger_accept_invalid_certs(true)` and `set_verify(SslVerifyMode::NONE)` turn off
    /// certificate checks, so any server can claim to be the one the client meant and read
    /// or change the traffic (CWE-295). For tests, a local certificate authority keeps the
    /// checks on.
    TlsVerificationDisabled, "tls-verification-disabled", Default, Error, ["security", "cwe-295"],
    "TLS certificate or host name verification is turned off"
}

impl TlsVerificationDisabled {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            let Some(arg) = c.arguments().next().map(unparen) else { continue };
            let name = text(c.name);
            let disabled = match name {
                "danger_accept_invalid_certs"
                | "danger_accept_invalid_hostnames"
                // the names reqwest 0.13 recommends
                | "tls_danger_accept_invalid_certs"
                | "tls_danger_accept_invalid_hostnames"
                | "accept_invalid_certs"
                | "accept_invalid_hostnames" => bool_literal(arg) == Some(true),
                "set_verify" | "verify" => ends_with(&path_text(arg), &["SslVerifyMode", "NONE"]),
                _ => false,
            };
            if disabled {
                cx.report(call, format!("`{name}` turns off TLS verification")).emit();
            }
        }
    }
}

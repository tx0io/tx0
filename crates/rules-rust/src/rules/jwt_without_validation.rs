use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `dangerous_insecure_decode` and `insecure_disable_signature_validation` read a token
    /// without verifying who signed it, so anyone can forge its claims. Their names say as
    /// much; outside a test they let a forged token pass as a valid one.
    JwtWithoutValidation, "token-signature-not-checked", Default, Error, ["security", "cwe-347"],
    "a JSON web token is decoded without checking its signature"
}

impl JwtWithoutValidation {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(METHOD_CALL_EXPR)) {
            let name = match call.kind() {
                CALL_EXPR => Call::of(call)
                    .and_then(|c| c.path())
                    .and_then(|p| p.trim_end_matches("::").rsplit("::").next().map(str::to_owned)),
                _ => MethodCall::of(call).map(|c| text(c.name).to_owned()),
            };
            let Some(name) = name else { continue };
            if matches!(
                name.as_str(),
                "dangerous_insecure_decode"
                    | "insecure_disable_signature_validation"
                    | "dangerous_unsafe_decode"
                    // the names of jsonwebtoken since version 10
                    | "insecure_decode"
                    | "insecure_decode_claims"
            ) {
                cx.report(call, "the token's signature is not checked, so its claims can be forged").emit();
            }
        }
    }
}

use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `dangerous_insecure_decode` and `insecure_disable_signature_validation` read a token
    /// without verifying who signed it, so anyone can forge its claims. Their names say as
    /// much; outside a test they let a forged token pass as a valid one. A function that
    /// reads a token this way and also decodes it with `decode`, which checks the signature,
    /// is left alone: it reads the key id first and verifies afterwards.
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
            let reads = matches!(
                name.as_str(),
                "dangerous_insecure_decode" | "dangerous_unsafe_decode"
                    // the names of jsonwebtoken since version 10
                    | "insecure_decode"
                    | "insecure_decode_claims"
            );
            if reads && verified_in_same_function(call) {
                continue;
            }
            if reads || name == "insecure_disable_signature_validation" {
                cx.report(call, "the token's signature is not checked, so its claims can be forged").emit();
            }
        }
    }
}

/// The function around `call` also decodes with `decode`, which checks the signature.
fn verified_in_same_function(call: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(function) = call.ancestors().find(|a| a.kind() == FN) else { return false };
    function.descendants().any(|node| {
        let name = match node.kind() {
            CALL_EXPR => Call::of(node)
                .and_then(|c| c.path())
                .and_then(|p| p.trim_end_matches("::").rsplit("::").next().map(str::to_owned)),
            METHOD_CALL_EXPR => MethodCall::of(node).map(|c| text(c.name).to_owned()),
            _ => None,
        };
        name.is_some_and(|n| n == "decode")
    })
}

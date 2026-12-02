use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, calls_named, unparen};

/// A JSON Web Token proves its claims only by its signature. Reading the claims without
/// checking it trusts whatever the sender wrote: anyone can make a token that says
/// `"admin": true` (CWE-347).
///
/// Reported are:
/// - `JWT.decode(token)` of the auth0 library whose subject or claims are read, in a file that
///   verifies no token (`JWT.require(...)` or a `verify(...)` call); reading the expiry or
///   the key id of a token, as a client does with its own, is left alone;
/// - jjwt's parsers that take unsigned tokens: `unsecured()`, `parseUnsecuredClaims`,
///   `parseUnsecuredContent` and the older `parseClaimsJwt` and `parsePlaintextJwt`;
/// - `parse(token)` on a jjwt parser built with `Jwts.parser()` in the same expression that
///   is given no key (`setSigningKey`, `verifyWith`, `keyLocator` and the like), which takes
///   an unsigned token as it is.
pub(crate) struct JwtWithoutVerification(RuleInfo);

impl JwtWithoutVerification {
    pub(crate) fn new() -> Self {
        Self(info(
            "jwt-without-verification",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-347"],
            "the claims of a JSON Web Token are read without checking its signature",
        ))
    }
}

impl Default for JwtWithoutVerification {
    fn default() -> Self {
        Self::new()
    }
}

/// Methods of a jjwt parser builder that give it a key to check signatures with.
const KEYED: [&str; 7] = [
    "setSigningKey",
    "setSigningKeyResolver",
    "verifyWith",
    "keyLocator",
    "decryptWith",
    "setSigningKeyBytes",
    "signWith",
];

impl Rule for JwtWithoutVerification {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&[
            "decode",
            "unsecured",
            "parseUnsecuredClaims",
            "parseUnsecuredContent",
            "parseClaimsJwt",
            "parsePlaintextJwt",
            "parse",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Tests decode the tokens they made themselves.
        if cx.in_test_file() {
            return;
        }
        let mut found: Vec<(SyntaxNode<'_>, &str)> = Vec::new();
        let verifies = cx.text_has("JWT.require") || cx.text_has(".verify(");
        if !verifies {
            for (node, call) in calls_named(cx, &["decode"]) {
                if call.arg_count() == 1
                    && call.receiver.is_some_and(|r| unparen(r).text() == b"JWT")
                    && claims_read(node)
                {
                    found.push((node, "`JWT.decode` reads the token without checking its signature"));
                }
            }
        }
        if cx.text_has("Jwts") {
            for (node, _) in calls_named(
                cx,
                &[
                    "unsecured",
                    "parseUnsecuredClaims",
                    "parseUnsecuredContent",
                    "parseClaimsJwt",
                    "parsePlaintextJwt",
                ],
            ) {
                if chain_from_parser(node) {
                    found.push((node, "this parser accepts tokens without a signature"));
                }
            }
            for (node, call) in calls_named(cx, &["parse"]) {
                if call.arg_count() == 1
                    && chain_from_parser(node)
                    && !chain_has(node, &KEYED)
                    && !chain_has(node, &["unsecured"])
                {
                    found.push((
                        node,
                        "this parser has no key, so it takes a token without a signature as it is",
                    ));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        found.dedup_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message)
                .note("verify the signature with the key, as `JWT.require(algorithm).build().verify(token)` or `Jwts.parser().verifyWith(key)`")
                .emit();
        }
    }
}

/// The calls of a chain below a call, innermost last.
fn chain(node: SyntaxNode<'_>) -> impl Iterator<Item = Call<'_>> {
    std::iter::successors(Call::of(node), |c| c.receiver.map(unparen).and_then(Call::of))
}

/// Whether a chain of calls starts at `Jwts.parser()` or `Jwts.parserBuilder()`.
fn chain_from_parser(node: SyntaxNode<'_>) -> bool {
    chain(node).any(|c| {
        (c.named("parser") || c.named("parserBuilder"))
            && c.receiver.is_some_and(|r| unparen(r).text() == b"Jwts")
    })
}

/// Whether a chain of calls has one of the methods.
fn chain_has(node: SyntaxNode<'_>, names: &[&str]) -> bool {
    chain(node).any(|c| names.iter().any(|n| c.named(n)))
}

/// Claims that say who the sender is or what it may do, as opposed to the expiry, the time
/// of issue or the key id, which a client reads from its own token.
const IDENTITY: [&str; 4] = ["getSubject", "getClaim", "getClaims", "getAudience"];

/// Whether the decoded token's identity claims are read: chained on the call, or on the local
/// variable it is stored in, within the same method.
fn claims_read(decode: SyntaxNode<'_>) -> bool {
    if let Some(next) = decode.parent().and_then(Call::of).filter(|c| c.receiver == Some(decode)) {
        return IDENTITY.iter().any(|m| next.named(m));
    }
    let Some(declarator) = decode.parent().filter(|p| p.kind() == tx0_java::kind::DECLARATOR) else {
        return false;
    };
    let Some(name) = crate::decl::name(declarator) else { return false };
    let Some(body) = decode
        .ancestors()
        .find(|a| a.kind() == tx0_java::kind::METHOD_DECL || a.kind() == tx0_java::kind::CONSTRUCTOR_DECL)
    else {
        return false;
    };
    body.descendants()
        .filter_map(Call::of)
        .any(|c| IDENTITY.iter().any(|m| c.named(m)) && c.receiver.is_some_and(|r| unparen(r).text() == name))
}

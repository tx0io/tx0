use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, INT_LITERAL, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, initializer, news_of, receiver_is, string_value};
use crate::scope::Scopes;
use crate::syntax::{Call, int_literal, unparen};

/// `generator.initialize(1024)` on a `KeyPairGenerator` for RSA makes keys that can be
/// factored with enough computing power, and the same goes for DSA and Diffie-Hellman keys
/// under 2048 bits, elliptic-curve keys under 224 bits and AES keys under 128 bits.
///
/// The algorithm is read from the `getInstance` call that initializes the generator's
/// variable, so a generator passed in from elsewhere is left alone.
pub(crate) struct SmallKey(RuleInfo);

impl SmallKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "small-key",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-326"],
            "a key is generated with fewer bits than its algorithm needs today",
        ))
    }
}

impl Default for SmallKey {
    fn default() -> Self {
        Self::new()
    }
}

/// The least key size in bits for an algorithm name, in upper case.
fn least_bits(algorithm: &str) -> Option<i64> {
    match algorithm {
        "RSA" | "DSA" | "DH" | "DIFFIEHELLMAN" => Some(2048),
        "EC" | "ECDSA" | "ECDH" => Some(224),
        "AES" => Some(128),
        _ => None,
    }
}

impl Rule for SmallKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["initialize", "init"]) {
            let Some(bits) = call.arguments().next().and_then(literal_int) else { continue };
            let Some(var) = call.receiver.and_then(|r| scopes.variable_of(r)) else { continue };
            let Some(init) = initializer(var.node).and_then(Call::of) else { continue };
            let generator = if call.named("initialize") { "KeyPairGenerator" } else { "KeyGenerator" };
            if !init.named("getInstance") || !receiver_is(&scopes, &init, generator) {
                continue;
            }
            let Some(algorithm) = init.arguments().next().and_then(string_value) else { continue };
            let algorithm = algorithm.to_ascii_uppercase();
            if let Some(least) = least_bits(&algorithm).filter(|least| bits < *least) {
                found.push((node, algorithm, bits, least));
            }
        }
        for expr in news_of(cx, &["RSAKeyGenParameterSpec"]) {
            let named = expr
                .child(CLASS_TYPE)
                .and_then(tx0_syntax::SyntaxNode::last_token)
                .is_some_and(|t| t.text() == b"RSAKeyGenParameterSpec");
            let bits =
                expr.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child).and_then(literal_int);
            if let (true, Some(bits)) = (named, bits)
                && bits < 2048
            {
                found.push((expr, "RSA".to_owned(), bits, 2048));
            }
        }
        found.sort_by_key(|(n, ..)| n.text_range().start);
        for (node, algorithm, bits, least) in found {
            cx.report(node, format!("a {bits}-bit {algorithm} key is too short"))
                .note(format!("{algorithm} keys need at least {least} bits"))
                .emit();
        }
    }
}

fn literal_int(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    let token = expr.first_token().filter(|t| t.kind() == INT_LITERAL)?;
    int_literal(token.text()).map(|(v, _)| v)
}

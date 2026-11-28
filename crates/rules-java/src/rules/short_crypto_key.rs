use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, LITERAL, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::strings::literal;
use crate::syntax::{Call, calls_named, int_literal, unparen};
use crate::types::names_class;

/// `generator.initialize(1024)` on an RSA, DSA or Diffie-Hellman key pair generator, or
/// `keyGenerator.init(64)` on an AES or similar key generator, makes keys short enough to
/// be broken with today's means (CWE-326). RSA, DSA and DH keys of 2048 bits, elliptic-curve
/// keys of 224 bits and symmetric keys of 128 bits are the usual minimum.
///
/// Reported when the generator is a local variable initialized in the same method with
/// `KeyPairGenerator.getInstance` or `KeyGenerator.getInstance` and a literal algorithm,
/// and the size is an integer literal below that minimum, and for an
/// `RSAKeyGenParameterSpec` made with fewer than 2048 bits.
pub(crate) struct ShortCryptoKey(RuleInfo);

impl ShortCryptoKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "short-crypto-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "a key generator is set to a key size that can be broken",
        ))
    }
}

impl Default for ShortCryptoKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShortCryptoKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (_, call) in calls_named(cx, &["initialize", "init"]) {
            if !(call.named("initialize") || call.named("init")) {
                continue;
            }
            let (Some(receiver), Some(size)) = (call.receiver, call.arguments().next()) else { continue };
            let Some(bits) = int_value(size) else { continue };
            let Some(var) = scopes.variable_of(receiver) else { continue };
            let Some(init) =
                var.node.children().last().filter(|_| var.node.child_token(tx0_java::kind::EQ).is_some())
            else {
                continue;
            };
            let Some(algorithm) = generator_algorithm(&scopes, init) else { continue };
            let upper = algorithm.to_ascii_uppercase();
            let minimum = match upper.as_str() {
                "RSA" | "DSA" | "DH" | "DIFFIEHELLMAN" => 2048,
                "EC" | "ECDSA" | "ECDH" => 224,
                "AES" | "HMACSHA256" | "HMACSHA512" => 128,
                _ => continue,
            };
            if bits >= minimum {
                continue;
            }
            cx.report(size, format!("a {bits}-bit {algorithm} key can be broken"))
                .note(format!("use at least {minimum} bits"))
                .emit();
        }
        for new in cx.nodes_of(NEW_EXPR) {
            let spec = new
                .child(CLASS_TYPE)
                .is_some_and(|t| names_type(&scopes, t, "java.security.spec.RSAKeyGenParameterSpec"));
            let Some(size) = new.child(ARG_LIST).and_then(SyntaxNode::first_child).filter(|_| spec) else {
                continue;
            };
            if let Some(bits) = int_value(size).filter(|b| *b < 2048) {
                cx.report(size, format!("a {bits}-bit RSA key can be broken"))
                    .note("use at least 2048 bits")
                    .emit();
            }
        }
    }
}

fn int_value(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    int_literal(expr.first_token()?.text()).map(|(v, _)| v)
}

/// The algorithm of `KeyPairGenerator.getInstance("RSA")` or `KeyGenerator.getInstance("AES")`.
fn generator_algorithm(scopes: &Scopes<'_>, init: SyntaxNode<'_>) -> Option<String> {
    let call = Call::of(unparen(init)).filter(|c| c.named("getInstance"))?;
    let receiver = call.receiver?;
    let generator = names_class(scopes, receiver, "java.security.KeyPairGenerator")
        || names_class(scopes, receiver, "javax.crypto.KeyGenerator");
    if !generator {
        return None;
    }
    literal(call.arguments().next()?)
}

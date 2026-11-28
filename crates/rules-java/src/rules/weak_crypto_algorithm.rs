use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_INIT, NEW_ARRAY_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::strings::literal;
use crate::syntax::calls_named;
use crate::types::names_class;

/// `MessageDigest.getInstance("MD5")`, `Cipher.getInstance("DES/CBC/PKCS5Padding")` and
/// `SSLContext.getInstance("TLSv1")` ask the platform for algorithms that are broken or
/// retired: collisions for MD5 and SHA-1 can be computed (CWE-328), DES, RC4 and Blowfish
/// keys or streams can be recovered, ECB mode, also the default of a bare `"AES"`, shows
/// patterns of the plain text, RSA without padding is malleable (CWE-327), and SSL 3 and
/// TLS 1.0 and 1.1 have known attacks. SHA-256, AES in GCM mode, RSA with OAEP and TLS 1.2
/// or later are the usual replacements.
///
/// The algorithm must be a string literal given to `getInstance` of `MessageDigest`,
/// `Cipher`, `KeyGenerator` or `SSLContext`, or a protocol in the array given to
/// `setEnabledProtocols`. The MD5 and SHA-1 methods of Commons Codec's `DigestUtils` and
/// Guava's `Hashing` count as asking for those digests.
pub(crate) struct WeakCryptoAlgorithm(RuleInfo);

impl WeakCryptoAlgorithm {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-crypto-algorithm",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327", "cwe-328"],
            "a digest, cipher or protocol known to be broken is requested by name",
        ))
    }
}

impl Default for WeakCryptoAlgorithm {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakCryptoAlgorithm {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (_, call) in calls_named(cx, &["getInstance"]) {
            let Some(receiver) = call.receiver.filter(|_| call.named("getInstance")) else { continue };
            let Some(arg) = call.arguments().next() else { continue };
            let Some(name) = literal(arg) else { continue };
            let problem = if names_class(&scopes, receiver, "java.security.MessageDigest") {
                digest(&name)
            } else if names_class(&scopes, receiver, "javax.crypto.Cipher") {
                cipher(&name)
            } else if names_class(&scopes, receiver, "javax.crypto.KeyGenerator") {
                weak_cipher(name.split('/').next().unwrap_or(""))
            } else if names_class(&scopes, receiver, "javax.net.ssl.SSLContext") {
                protocol(&name)
            } else {
                None
            };
            let Some(problem) = problem else { continue };
            cx.report(arg, format!("`{name}` {problem}")).emit();
        }
        for (expr, call) in calls_named(cx, &DIGEST_METHODS) {
            let Some(receiver) = call.receiver else { continue };
            let library = names_class(&scopes, receiver, "org.apache.commons.codec.digest.DigestUtils")
                || (call.arg_count() == 0
                    && names_class(&scopes, receiver, "com.google.common.hash.Hashing"));
            if library {
                let name = String::from_utf8_lossy(call.name.text());
                cx.report(expr, format!("`{name}` {WEAK_DIGEST}")).emit();
            }
        }
        for (_, call) in calls_named(cx, &["setEnabledProtocols"]) {
            let Some(array) = call.arguments().next().filter(|_| call.arg_count() == 1) else { continue };
            let init = if array.kind() == NEW_ARRAY_EXPR { array.child(ARRAY_INIT) } else { Some(array) };
            for element in
                init.filter(|i| i.kind() == ARRAY_INIT).into_iter().flat_map(tx0_syntax::SyntaxNode::children)
            {
                let Some(name) = literal(element) else { continue };
                if let Some(problem) = protocol(&name) {
                    cx.report(element, format!("`{name}` {problem}")).emit();
                }
            }
        }
    }
}

/// The weak digests of Commons Codec's `DigestUtils` and Guava's `Hashing`.
const DIGEST_METHODS: [&str; 12] = [
    "md2",
    "md2Hex",
    "md5",
    "md5Hex",
    "sha",
    "shaHex",
    "sha1",
    "sha1Hex",
    "md5Digest",
    "sha1Digest",
    "getMd5Digest",
    "getSha1Digest",
];

const WEAK_DIGEST: &str = "is a digest whose collisions can be computed; SHA-256 or stronger resists that";

fn digest(name: &str) -> Option<&'static str> {
    let upper = name.to_ascii_uppercase();
    matches!(upper.as_str(), "MD2" | "MD4" | "MD5" | "SHA" | "SHA1" | "SHA-1").then_some(WEAK_DIGEST)
}

fn weak_cipher(algorithm: &str) -> Option<&'static str> {
    let upper = algorithm.to_ascii_uppercase();
    ["DES", "DESEDE", "TRIPLEDES", "RC2", "RC4", "ARCFOUR", "BLOWFISH"]
        .contains(&upper.as_str())
        .then_some("is a cipher whose keys or output can be recovered; AES in GCM mode is the usual choice")
}

fn cipher(name: &str) -> Option<&'static str> {
    let upper = name.to_ascii_uppercase();
    let mut parts = upper.split('/');
    let algorithm = parts.next().unwrap_or("");
    let mode = parts.next();
    let padding = parts.next();
    if let Some(problem) = weak_cipher(algorithm) {
        return Some(problem);
    }

    if mode == Some("ECB") && algorithm != "RSA" || (algorithm == "AES" && mode.is_none()) {
        return Some("uses ECB mode, which shows patterns of the plain text; GCM mode does not");
    }
    if algorithm == "RSA" && padding == Some("NOPADDING") {
        return Some("is RSA without padding, which is malleable; OAEP padding is not");
    }
    None
}

fn protocol(name: &str) -> Option<&'static str> {
    let upper = name.to_ascii_uppercase();
    matches!(upper.as_str(), "SSL" | "SSLV2" | "SSLV3" | "TLSV1" | "TLSV1.1")
        .then_some("is a protocol version with known attacks; TLS 1.2 or later is not")
}

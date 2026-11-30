use tx0_rule::Context;
use tx0_rust::kind::CALL_EXPR;

use crate::syntax::*;

declare! {
    /// RSA, DSA and Diffie-Hellman keys shorter than 2048 bits can be broken with the
    /// computing power available today, and standards no longer accept them for new keys
    /// (CWE-326). Generating a key of 2048 bits or more, or switching to elliptic curves,
    /// keeps signatures and key exchange secure.
    ///
    /// Reported for key generation in the `rsa` and `openssl` crates with a literal size
    /// below 2048 bits.
    WeakKeySize, "weak-key-size", Recommended, Warning, ["security", "cwe-326"],
    "an RSA, DSA or Diffie-Hellman key is generated with fewer than 2048 bits"
}

/// Calls that generate a key, with the position of the size among their arguments.
const GENERATORS: [(&[&str], usize, &str); 7] = [
    (&["RsaPrivateKey", "new"], 1, "RSA"),
    (&["RsaPrivateKey", "new_with_exp"], 1, "RSA"),
    (&["Rsa", "generate"], 0, "RSA"),
    (&["Rsa", "generate_with_e"], 0, "RSA"),
    (&["Dsa", "generate"], 0, "DSA"),
    (&["Dh", "generate_params"], 0, "Diffie-Hellman"),
    (&["dsa", "Components", "generate"], 1, "DSA"),
];

impl WeakKeySize {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("Rsa") && !cx.text_has("Dsa") && !cx.text_has("Dh::") && !cx.text_has("Components") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some((_, position, algorithm)) =
                GENERATORS.iter().find(|(path, _, _)| c.path_ends_with(path))
            else {
                continue;
            };
            let Some(size) = c.arguments().nth(*position) else { continue };
            let Some(bits) = int_value(size) else { continue };
            if bits >= 2048 || in_test(cx, call) {
                continue;
            }
            cx.report(size, format!("a {algorithm} key of {bits} bits is too short to be secure"))
                .note("use at least 2048 bits")
                .emit();
        }
    }
}

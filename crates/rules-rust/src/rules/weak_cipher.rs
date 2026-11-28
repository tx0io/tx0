use tx0_rule::Context;
use tx0_rust::kind::CALL_EXPR;

use crate::syntax::{Call, ends_with};

declare! {
    /// DES, triple DES, RC4 and Blowfish are broken or too small for today's attacks, and
    /// ECB mode leaks the structure of the plaintext whatever the cipher (CWE-327). An
    /// authenticated mode of AES or ChaCha20-Poly1305 is the usual choice.
    WeakCipher, "weak-cipher", Recommended, Warning, ["security", "cwe-327"],
    "a broken cipher or the ECB mode is used"
}

impl WeakCipher {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(path) = Call::of(call).and_then(|c| c.path()) else { continue };
            let segments: Vec<&str> = path.split("::").collect();
            let [.., ty, function] = segments.as_slice() else { continue };
            let weak = match (*ty, *function) {
                (
                    "Des" | "TdesEde3" | "TdesEde2" | "Rc4" | "Blowfish",
                    "new" | "new_from_slice" | "new_from_slices",
                ) => Some(*ty),
                ("Cipher", f)
                    if f.starts_with("des")
                        || f.starts_with("rc4")
                        || f.starts_with("bf_")
                        || f.ends_with("_ecb") =>
                {
                    Some(*function)
                }
                _ => None,
            };
            let ecb = ends_with(&path, &["ecb", "Encryptor", "new"])
                || ends_with(&path, &["ecb", "Decryptor", "new"]);
            if let Some(name) = weak {
                cx.report(call, format!("`{name}` is a broken cipher or mode")).emit();
            } else if ecb {
                cx.report(call, "ECB mode leaks the structure of the plaintext").emit();
            }
        }
    }
}

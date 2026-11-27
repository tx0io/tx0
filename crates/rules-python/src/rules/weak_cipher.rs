use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::ATTRIBUTE_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{calls_named, qualified};
use crate::scope::Scopes;

/// `DES.new(key, DES.MODE_CBC)`, `algorithms.ARC4(key)`, `AES.MODE_ECB`: DES, triple DES,
/// RC2, RC4, Blowfish and IDEA have keys or blocks small enough to be broken, and ECB mode
/// encrypts equal blocks to equal output, which shows the shape of the data (CWE-327).
/// AES in GCM mode, or ChaCha20-Poly1305, encrypt and authenticate.
///
/// Reported are the `new` functions of those ciphers in `PyCryptodome` and `PyCrypto`, the
/// cipher classes of `cryptography`, and mentions of ECB mode in both.
pub(crate) struct WeakCipher(RuleInfo);

impl WeakCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cipher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a broken cipher or the ECB mode encrypts data",
        ))
    }
}

impl Default for WeakCipher {
    fn default() -> Self {
        Self::new()
    }
}

const BROKEN: &[&str] = &["DES", "DES3", "ARC2", "ARC4", "Blowfish", "XOR", "CAST"];
const HAZMAT: &[&str] = &["ARC4", "TripleDES", "Blowfish", "IDEA", "CAST5", "SEED"];

/// The names of the broken ciphers and modes, made once.
static NAMES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(names);

fn names() -> Vec<String> {
    let mut names = Vec::new();
    for package in ["Crypto", "Cryptodome"] {
        for cipher in BROKEN {
            names.push(format!("{package}.Cipher.{cipher}.new"));
        }
    }
    for cipher in HAZMAT {
        names.push(format!("cryptography.hazmat.primitives.ciphers.algorithms.{cipher}"));
        names.push(format!("cryptography.hazmat.decrepit.ciphers.algorithms.{cipher}"));
    }
    names.push("cryptography.hazmat.primitives.ciphers.modes.ECB".to_owned());
    names
}

impl Rule for WeakCipher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&str> = NAMES.iter().map(String::as_str).collect();
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let what = name.trim_end_matches(".new").rsplit('.').next().unwrap_or(&name).to_owned();
            let message = if what == "ECB" {
                "ECB mode encrypts equal blocks to equal output".to_owned()
            } else {
                format!("the cipher {what} can be broken")
            };
            cx.report(call, message).note("use AES in GCM mode or ChaCha20-Poly1305").emit();
        }
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            if crate::api::last_name(attr) != Some(b"MODE_ECB") {
                continue;
            }
            if !crate::api::guess(cx, attr).is_some_and(|g| g.starts_with("Crypto")) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = qualified(scopes, attr) else { continue };
            if !(name.starts_with("Crypto.Cipher.") || name.starts_with("Cryptodome.Cipher.")) {
                continue;
            }
            cx.report(attr, "ECB mode encrypts equal blocks to equal output")
                .note("use AES in GCM mode or ChaCha20-Poly1305")
                .emit();
        }
    }
}

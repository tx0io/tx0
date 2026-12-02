use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use super::world_writable_mode::int_value;
use crate::api::{Args, calls_named};
use crate::syntax::unparen;

/// `rsa.generate_private_key(public_exponent=65537, key_size=1024)`: RSA and DSA keys
/// shorter than 2048 bits can be factored or broken with resources that are within reach
/// today (CWE-326).
///
/// Reported are integer literals below 2048 given as the key size to the key generators
/// of `cryptography`, `PyCryptodome`, `PyCrypto` and `paramiko` (`RSAKey.generate`,
/// `DSSKey.generate`).
pub(crate) struct WeakKeySize(RuleInfo);

impl WeakKeySize {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "weak-key-size",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-326"],
            "an RSA or DSA key is made shorter than 2048 bits",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for WeakKeySize {
    fn default() -> Self {
        Self::new()
    }
}

/// Generators and where their key size is: position and keyword.
const GENERATORS: &[(&str, usize, &str)] = &[
    ("cryptography.hazmat.primitives.asymmetric.rsa.generate_private_key", 1, "key_size"),
    ("cryptography.hazmat.primitives.asymmetric.dsa.generate_private_key", 0, "key_size"),
    ("cryptography.hazmat.primitives.asymmetric.dsa.generate_parameters", 0, "key_size"),
    ("Crypto.PublicKey.RSA.generate", 0, "bits"),
    ("Crypto.PublicKey.DSA.generate", 0, "bits"),
    ("Cryptodome.PublicKey.RSA.generate", 0, "bits"),
    ("Cryptodome.PublicKey.DSA.generate", 0, "bits"),
    ("paramiko.RSAKey.generate", 0, "bits"),
    ("paramiko.DSSKey.generate", 0, "bits"),
    ("paramiko.rsakey.RSAKey.generate", 0, "bits"),
    ("paramiko.dsskey.DSSKey.generate", 0, "bits"),
];

impl Rule for WeakKeySize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&str> = GENERATORS.iter().map(|g| g.0).collect();
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(&(_, position, keyword)) = GENERATORS.iter().find(|g| g.0 == name) else { continue };
            let Some(args) = Args::of(call) else { continue };
            let Some(size) = args.get(position, keyword).map(unparen).filter(|s| s.kind() == LITERAL) else {
                continue;
            };
            let Some(bits) = int_value(size).filter(|b| *b < 2048) else { continue };
            cx.report(size, format!("a key of {bits} bits can be broken"))
                .note("use at least 2048 bits")
                .emit();
        }
    }
}

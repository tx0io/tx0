use tx0_rule::Context;
use tx0_rust::kind::CALL_EXPR;

use crate::syntax::{Call, ends_with};

declare! {
    /// MD5 and SHA-1 are broken as cryptographic hashes: collisions can be computed, so
    /// they cannot protect integrity or authenticity (CWE-328). Passwords need a slow
    /// password hash such as Argon2; signatures and integrity checks need SHA-256 or newer.
    /// For checksums and cache keys where no attacker is involved, a fast non-cryptographic
    /// hash says so more clearly.
    WeakHash, "weak-hash", Recommended, Warning, ["security", "cwe-328"],
    "MD5 or SHA-1 is used"
}

const CALLS: [&[&str]; 9] = [
    &["md5", "compute"],
    &["Md5", "new"],
    &["Md5", "digest"],
    &["Md5", "default"],
    &["Sha1", "new"],
    &["Sha1", "digest"],
    &["Sha1", "default"],
    &["Sha1", "from"],
    &["MessageDigest", "md5"],
];

impl WeakHash {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(path) = Call::of(call).and_then(|c| c.path()) else { continue };
            if CALLS.iter().any(|c| ends_with(&path, c)) || ends_with(&path, &["MessageDigest", "sha1"]) {
                let algorithm = if path.to_ascii_lowercase().contains("md5") { "MD5" } else { "SHA-1" };
                cx.report(call, format!("{algorithm} is broken as a cryptographic hash")).emit();
            }
        }
    }
}

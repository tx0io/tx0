use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `md5.Sum(data)` or `sha1.New()`: both hashes are broken for collision resistance, so
/// anything that relies on two inputs never sharing a hash, such as a signature, a
/// certificate fingerprint, an integrity check of downloaded data or a password hash, can
/// be fooled. SHA-256 from `crypto/sha256` is as easy to use; passwords need a slow,
/// salted function such as bcrypt, scrypt or argon2.
///
/// Calls of `New` and `Sum` of `crypto/md5` and of `New` and `Sum` of `crypto/sha1` are
/// reported, resolved through the imports. Many uses are not about security at all, such
/// as cache keys, checksums that a protocol prescribes or content addressing, so the rule
/// is strict.
pub(crate) struct WeakHash(RuleInfo);

impl WeakHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-hash",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-328"],
            "MD5 or SHA-1 is used, whose collisions can be produced at will",
        ))
    }
}

impl Default for WeakHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["crypto/md5", "crypto/sha1"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"crypto/md5") && !scope::imports(tree, b"crypto/sha1") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let hash = match called(&scopes, call) {
                Some((b"crypto/md5", b"New" | b"Sum")) => "MD5",
                Some((b"crypto/sha1", b"New" | b"Sum")) => "SHA-1",
                _ => continue,
            };
            cx.report(call, format!("{hash} is broken for collisions"))
                .note("use SHA-256 or stronger, or a password hash such as bcrypt for passwords")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `pbkdf2.Key(password, []byte("s3cr3t-salt"), 4096, 32, sha256.New)`: a salt makes the
/// same password hash differently for each account, so that precomputed tables and one
/// guess against all accounts at once do not work. A salt written into the program is the
/// same for everyone and defeats that. Each password gets its own random salt from
/// `crypto/rand`, stored next to the hash.
///
/// Reported are salts that are constant bytes, as described for constant byte values of
/// the pack, given to `Key` of `golang.org/x/crypto/pbkdf2`, `crypto/pbkdf2` or
/// `golang.org/x/crypto/scrypt`, or to `Key` or `IDKey` of `golang.org/x/crypto/argon2`.
pub(crate) struct ConstantSalt(RuleInfo);

impl ConstantSalt {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-salt",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-760"],
            "a password is hashed with a salt written into the program, the same for every password",
        ))
    }
}

impl Default for ConstantSalt {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions with the position of their salt.
const FUNCTIONS: [(&[u8], &[u8], usize); 5] = [
    (b"golang.org/x/crypto/pbkdf2", b"Key", 1),
    (b"crypto/pbkdf2", b"Key", 2),
    (b"golang.org/x/crypto/scrypt", b"Key", 1),
    (b"golang.org/x/crypto/argon2", b"Key", 1),
    (b"golang.org/x/crypto/argon2", b"IDKey", 1),
];

impl Rule for ConstantSalt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !FUNCTIONS.iter().any(|(p, ..)| scope::imports(tree, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((package, function)) = called(&scopes, call) else { continue };
            let Some(&(_, _, at)) = FUNCTIONS.iter().find(|(p, f, _)| *p == package && *f == function) else {
                continue;
            };
            let Some(salt) = arguments(call).get(at).copied() else { continue };
            if !crate::syntax::constant_bytes(&scopes, salt) {
                continue;
            }
            cx.report(salt, "the salt is written into the program, so every password gets the same one")
                .note("make a random salt for each password with `crypto/rand` and store it with the hash")
                .emit();
        }
    }
}

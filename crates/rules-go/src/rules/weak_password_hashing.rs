use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value, unparen};

/// `bcrypt.GenerateFromPassword(pw, 4)` or `pbkdf2.Key(pw, salt, 1000, 32, sha256.New)`: a
/// password hash is slow on purpose, so that guessing passwords from a stolen hash takes
/// long. A low cost or a small number of iterations makes each guess cheap. Current
/// guidance asks for a bcrypt cost of at least 10, hundreds of thousands of PBKDF2
/// iterations, and an scrypt work factor of at least 2^15.
///
/// Reported are a bcrypt cost below 10, given as a literal or as `bcrypt.MinCost`, a PBKDF2
/// iteration count below 10000 for `golang.org/x/crypto/pbkdf2` and `crypto/pbkdf2`, and
/// an scrypt `N` below 16384, each as an integer literal.
pub(crate) struct WeakPasswordHashing(RuleInfo);

impl WeakPasswordHashing {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-password-hashing",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-916"],
            "a password hash is computed with a cost or iteration count that makes guessing cheap",
        ))
    }
}

impl Default for WeakPasswordHashing {
    fn default() -> Self {
        Self::new()
    }
}

const BCRYPT: &[u8] = b"golang.org/x/crypto/bcrypt";
const PBKDF2: &[u8] = b"golang.org/x/crypto/pbkdf2";
const SCRYPT: &[u8] = b"golang.org/x/crypto/scrypt";

impl Rule for WeakPasswordHashing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if ![BCRYPT, PBKDF2, SCRYPT, b"crypto/pbkdf2"].iter().any(|p| scope::imports(tree, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((package, function)) = called(&scopes, call) else { continue };
            let (at, minimum, what) = match (package, function) {
                (BCRYPT, b"GenerateFromPassword") => (1, 10, "a bcrypt cost"),
                (PBKDF2, b"Key") => (2, 10_000, "PBKDF2 iterations"),
                (b"crypto/pbkdf2", b"Key") => (3, 10_000, "PBKDF2 iterations"),
                (SCRYPT, b"Key") => (2, 16_384, "an scrypt work factor"),
                _ => continue,
            };
            let Some(&arg) = arguments(call).get(at) else { continue };
            let value = int_value(arg)
                .or_else(|| (scopes.imported(unparen(arg)) == Some((BCRYPT, b"MinCost"))).then_some(4));
            let Some(value) = value else { continue };
            if value < minimum {
                cx.report(arg, format!("{what} of {value} makes each guess cheap"))
                    .note(format!("use at least {minimum}"))
                    .emit();
            }
        }
    }
}

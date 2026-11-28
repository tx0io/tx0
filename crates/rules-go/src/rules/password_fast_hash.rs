use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, IDENT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `sha256.Sum256([]byte(password))`: general-purpose hashes are built to be fast, so
/// someone with a copy of the hashes tries billions of guesses per second, and without a
/// salt one table cracks every account. Passwords are stored with a slow, salted function
/// made for them: `bcrypt`, `scrypt` or `argon2`.
///
/// Reported are calls of `Sum` and `Sum256`, `Sum224`, `Sum512`, `Sum384` of `crypto/md5`,
/// `crypto/sha1`, `crypto/sha256` and `crypto/sha512`, resolved through the imports,
/// whose argument mentions a variable or field whose name contains `password`, `passwd` or
/// `pwd`, in any case.
pub(crate) struct PasswordFastHash(RuleInfo);

impl PasswordFastHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "password-fast-hash",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-916"],
            "a password is hashed with a fast general-purpose hash instead of a password hashing function",
        ))
    }
}

impl Default for PasswordFastHash {
    fn default() -> Self {
        Self::new()
    }
}

const PACKAGES: [&[u8]; 4] = [b"crypto/md5", b"crypto/sha1", b"crypto/sha256", b"crypto/sha512"];

impl Rule for PasswordFastHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !PACKAGES.iter().any(|p| scope::imports(cx.tree(), p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((package, function)) = called(&scopes, call) else { continue };
            if !PACKAGES.contains(&package) || !function.starts_with(b"Sum") {
                continue;
            }
            let Some(arg) = arguments(call).first().copied() else { continue };
            let Some(name) = password(arg) else { continue };
            cx.report(call, format!("`{name}` is hashed with a fast hash, which makes guessing it cheap"))
                .note("store passwords with `bcrypt`, `scrypt` or `argon2`")
                .emit();
        }
    }
}

/// The first variable or field in an expression whose name says it holds a password.
fn password(expr: SyntaxNode<'_>) -> Option<String> {
    std::iter::once(expr).chain(expr.descendants()).find_map(|n| {
        let token = match n.kind() {
            k if k == NAME => n.first_token()?,
            k if k == SELECTOR_EXPR => n.child_token(IDENT)?,
            _ => return None,
        };
        let name = String::from_utf8_lossy(token.text()).into_owned();
        let lower = name.to_ascii_lowercase();
        ["password", "passwd", "pwd"].iter().any(|w| lower.contains(w)).then_some(name)
    })
}

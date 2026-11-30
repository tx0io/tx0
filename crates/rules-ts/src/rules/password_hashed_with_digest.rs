use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR, NAME_REF, SHORTHAND_PROPERTY};

use super::digest_compared_with_equals::made_by;
use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{arguments, callee, member, unparen};

/// `createHash("sha256").update(password).digest("hex")`: general-purpose hashes are built
/// to be fast, so whoever gets the stored hashes can try billions of guesses per second on
/// a graphics card, and the same password always gives the same hash, which lookup tables
/// exploit (CWE-916). Password hashes such as `crypto.scrypt`, bcrypt or Argon2 are slow
/// and salted on purpose.
///
/// Reported are `update` calls on an object made by `createHash`, directly or through a
/// constant, whose data mentions a variable or property named as a password, such as
/// `password`, `passwd`, `pwd`, `passphrase` or `newPassword`. Clients that hash a password
/// because a remote service asks for it also make findings, which is why the rule is
/// strict.
pub(crate) struct PasswordHashedWithDigest(RuleInfo);

impl PasswordHashedWithDigest {
    pub(crate) fn new() -> Self {
        Self(info(
            "password-hashed-with-digest",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-916"],
            "a password goes into a fast general-purpose hash such as SHA-256 instead of a password hash",
        ))
    }
}

impl Default for PasswordHashedWithDigest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PasswordHashedWithDigest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["createHash"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("pass") && !cx.text_has("pwd") && !cx.text_has("Pass") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["update"]) {
            if call.kind() != CALL_EXPR {
                continue;
            }
            let Some((object, _)) = callee(call).and_then(member) else { continue };
            let Some(data) = arguments(call).first().copied() else { continue };
            if mentions_password(data) && made_by(&scopes, object, "createHash", 0) {
                found.push(data);
            }
        }
        for data in found {
            cx.report(data, "this password is hashed with a fast general-purpose hash")
                .note("use a password hash such as `crypto.scrypt`, bcrypt or Argon2, with a salt")
                .emit();
        }
    }
}

/// Whether an expression mentions a variable or property named as a password, other than
/// as the name of a called function.
fn mentions_password(data: SyntaxNode<'_>) -> bool {
    std::iter::once(data).chain(data.descendants()).any(|n| {
        let name = match n.kind() {
            k if k == NAME_REF || k == SHORTHAND_PROPERTY => n.first_token(),
            k if k == MEMBER_EXPR => n.last_token(),
            _ => None,
        };
        let called = n.parent().is_some_and(|p| p.kind() == CALL_EXPR && callee(p) == Some(unparen(n)));
        !called && name.is_some_and(|t| password_name(t.text()))
    })
}

fn password_name(name: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(name).to_ascii_lowercase();
    let lower = lower.trim_start_matches('_');
    ["password", "passwd", "pwd", "passphrase"]
        .iter()
        .any(|p| lower == *p || lower.ends_with(&format!("_{p}")) || (p.len() > 3 && lower.ends_with(p)))
}

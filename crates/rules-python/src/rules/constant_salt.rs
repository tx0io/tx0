use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, KEYWORD_ARG, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{arguments, keyword};
use crate::scope::Scopes;

use super::info;

/// A salt makes the same password hash differently for every user, so that one table of
/// precomputed hashes cannot crack them all. A salt written in the code is the same for
/// everyone and gives no such protection. Reported are string and bytes literals given as
/// the salt of `hashlib.pbkdf2_hmac`, `hashlib.scrypt` and `bcrypt.hashpw`.
pub(crate) struct ConstantSalt(RuleInfo);

impl ConstantSalt {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-salt",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-760"],
            "a password is hashed with a salt written in the source",
        ))
    }
}

impl Default for ConstantSalt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantSalt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let text = callee.text();
            if !(text.ends_with(b"pbkdf2_hmac") || text.ends_with(b"scrypt") || text.ends_with(b"hashpw")) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let position = match crate::api::callee(scopes, call).as_deref() {
                Some("hashlib.pbkdf2_hmac") => 2,
                Some("hashlib.scrypt" | "bcrypt.hashpw") => 1,
                _ => continue,
            };
            let positional: Vec<_> =
                arguments(call).into_iter().filter(|a| a.kind() != KEYWORD_ARG).collect();
            let salt = keyword(call, b"salt").or_else(|| positional.get(position).copied());
            if let Some(salt) = salt.filter(|s| s.kind() == STRING_LIT) {
                cx.report(salt, "this salt is written in the source, so it is the same for every password")
                    .emit();
            }
        }
    }
}

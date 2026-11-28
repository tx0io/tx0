use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, news_of};

/// `NoOpPasswordEncoder` stores passwords as they are, and `StandardPasswordEncoder`,
/// `MessageDigestPasswordEncoder`, `Md4PasswordEncoder` and `LdapShaPasswordEncoder` hash
/// them with fast digests that a graphics card tries billions of times per second
/// (CWE-916). Spring Security deprecates them all in favour of adaptive functions such as
/// bcrypt, scrypt, PBKDF2 or Argon2.
///
/// Reported is the use of one of these encoders.
pub(crate) struct WeakPasswordEncoder(RuleInfo);

impl WeakPasswordEncoder {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-password-encoder",
            Tier::Default,
            Level::Error,
            &["security", "cwe-916"],
            "a password encoder keeps passwords readable or hashes them with a quick digest",
        ))
    }
}

impl Default for WeakPasswordEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakPasswordEncoder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR, tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for new in news_of(
            cx,
            &[
                "StandardPasswordEncoder",
                "MessageDigestPasswordEncoder",
                "Md4PasswordEncoder",
                "LdapShaPasswordEncoder",
            ],
        ) {
            found.push((new, "this encoder hashes passwords with a fast digest that is easy to crack"));
        }
        for (node, call) in calls_named(cx, &["getInstance"]) {
            if call.receiver.is_some_and(|r| r.text().ends_with(b"NoOpPasswordEncoder")) {
                found.push((node, "this encoder stores passwords in plain text"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

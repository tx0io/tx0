use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, receiver_is};
use crate::scope::Scopes;

/// `User.withDefaultPasswordEncoder()` builds a user whose password is written in the code
/// and hashed when the application starts. Spring Security deprecates it as meant for
/// samples only: the password sits in the source and in the built artifact, where anyone
/// who can read either can log in (CWE-798). Real users come from a store, with passwords
/// hashed ahead of time.
///
/// Reported is a call of `User.withDefaultPasswordEncoder()` outside test code.
pub(crate) struct DefaultPasswordEncoderUser(RuleInfo);

impl DefaultPasswordEncoderUser {
    pub(crate) fn new() -> Self {
        Self(info(
            "sample-user-in-code",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-798"],
            "a user with a password written in the code is made with `User.withDefaultPasswordEncoder()`",
        ))
    }
}

impl Default for DefaultPasswordEncoderUser {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultPasswordEncoderUser {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["withDefaultPasswordEncoder"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() {
            return;
        }
        let scopes = Scopes::of(cx);
        let found: Vec<_> = calls_named(cx, &["withDefaultPasswordEncoder"])
            .into_iter()
            .filter(|(_, call)| call.arg_count() == 0 && receiver_is(&scopes, call, "User"))
            .map(|(node, _)| node)
            .collect();
        for node in found {
            cx.report(node, "this user's password is written in the code")
                .note("`withDefaultPasswordEncoder` is meant for samples; load users from a store with hashed passwords")
                .emit();
        }
    }
}

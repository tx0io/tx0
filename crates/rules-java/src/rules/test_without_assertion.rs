use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ASSERT_STMT, METHOD_CALL};

use super::test_code::test_methods;
use crate::syntax::Call;

/// A test without an assertion passes as long as nothing throws, so it guards much less
/// than its name suggests.
///
/// Reported is a test method, not expecting an exception through its annotation, whose body
/// has no `assert` statement and calls nothing whose name starts with `assert`, `verify`,
/// `expect`, `check`, `should`, `fail`, `then`, `must` or `validate`, and calls no method
/// without a receiver, which may be a helper that asserts.
pub(crate) struct TestWithoutAssertion(RuleInfo);

impl TestWithoutAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-checks-nothing",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test method checks nothing: it calls no assertion, verification or helper of its class",
        ))
    }
}

impl Default for TestWithoutAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestWithoutAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let words: [&[u8]; 9] =
            [b"assert", b"verify", b"expect", b"check", b"should", b"fail", b"then", b"must", b"validate"];
        let mut found = Vec::new();
        for method in test_methods(cx) {
            if method.text().windows(8).any(|w| w == b"expected") {
                continue;
            }
            let Some(body) = crate::decl::body(method) else { continue };
            let checks = body.descendants().any(|d| {
                if d.kind() == ASSERT_STMT {
                    return true;
                }
                if d.kind() != METHOD_CALL {
                    return false;
                }
                let Some(call) = Call::of(d) else { return false };
                let lower = call.name.text().to_ascii_lowercase();
                call.receiver.is_none() || words.iter().any(|w| lower.starts_with(w))
            });
            if !checks {
                found.push(method);
            }
        }
        for method in found {
            cx.report(method.child(tx0_java::kind::NAME).unwrap_or(method), "this test checks nothing")
                .emit();
        }
    }
}

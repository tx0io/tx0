use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, INVOCATION_EXPR, METHOD_DECL, NAME, THROW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{body, is_test_method, name_text};

use super::info;

/// A test that never asserts checks only that the code does not throw, which is rarely all
/// that was meant. The rule looks for calls whose name or receiver mentions `Assert`,
/// `Should`, `Verify`, `Expect`, `Throws`, `Check` or `Fail`, and for `throw`, anywhere in the
/// test; helpers called from the test that assert are not followed, so tests delegating to
/// them can be suppressed.
pub(crate) struct TestWithoutAssertion(RuleInfo);

impl TestWithoutAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-without-assertion",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a test method calls no assertion, so it passes as long as nothing throws",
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
        if !crate::syntax::text_has(cx, &["Fact", "Test", "Theory"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            if !is_test_method(method) {
                continue;
            }
            let Some(code) = body(method) else { continue };
            if code.kind() == BLOCK && code.children().next().is_none() {
                continue;
            }
            let checks = code.descendants().any(|n| {
                n.kind() == THROW_STMT
                    || n.kind() == THROW_EXPR
                    || (n.kind() == INVOCATION_EXPR && {
                        let callee =
                            n.first_child().map(|c| c.text().to_ascii_lowercase()).unwrap_or_default();
                        WORDS.iter().any(|w| callee.windows(w.len()).any(|x| x == w.as_bytes()))
                    })
            });
            if !checks {
                let name = name_text(method);
                cx.report(method.child(NAME).unwrap_or(method), format!("the test `{name}` asserts nothing"))
                    .emit();
            }
        }
    }
}

const WORDS: [&str; 9] =
    ["assert", "should", "verify", "expect", "throws", "check", "fail", "ensure", "snapshot"];

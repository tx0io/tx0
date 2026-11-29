use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use super::info;

/// `[ExpectedException]` makes the test pass if the exception comes from anywhere in it,
/// including the setup before the call under test. `Assert.ThrowsException` or
/// `Assert.Throws` around the one call says exactly where it must come from.
pub(crate) struct ExpectedExceptionAttribute(RuleInfo);

impl ExpectedExceptionAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "expected-exception-attribute",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test expects an exception with `[ExpectedException]`, which passes when any line of the test throws it",
        ))
    }
}

impl Default for ExpectedExceptionAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExpectedExceptionAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["ExpectedException"]) {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE) {
            if attr.child(NAMED_TYPE).is_some_and(|n| {
                n.text() == b"ExpectedException" || n.text() == b"ExpectedExceptionAttribute"
            }) {
                cx.report(attr, "the exception may come from any line of the test")
                    .note("assert the exception around the one call")
                    .emit();
            }
        }
    }
}

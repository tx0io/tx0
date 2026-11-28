use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::ANNOTATION;

/// `@Test(expected = IOException.class)` passes if anything in the test throws, including
/// the setup lines before the call that should. `assertThrows` around that call says which
/// call must throw.
pub(crate) struct ExpectedExceptionAttribute(RuleInfo);

impl ExpectedExceptionAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "expected-exception-attribute",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a test expects an exception through the `expected` element of `@Test`, which passes when any line of the test throws it",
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
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            if super::facts::annotation_simple_name(annotation) == Some(b"Test")
                && super::facts::annotation_value(annotation, "expected").is_some()
            {
                found.push(annotation);
            }
        }
        for annotation in found {
            cx.report(annotation, "any line of this test may throw the expected exception").emit();
        }
    }
}

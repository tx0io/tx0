use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, NAME};

use super::support::Occurrences;

/// `@Rule TemporaryFolder folder` creates a folder for each test; `ExpectedException` and
/// `TestName` do nothing unless a test calls them. Declared and never used, they cost a
/// rule per test and mislead readers.
///
/// Reported is a field marked `@Rule` or `@ClassRule` of type `TemporaryFolder`,
/// `ExpectedException` or `TestName` that the file never mentions again.
pub(crate) struct UnusedTestRule(RuleInfo);

impl UnusedTestRule {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-test-rule",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a JUnit 4 rule that only works when the test uses it, such as a temporary folder, is declared but never used",
        ))
    }
}

impl Default for UnusedTestRule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedTestRule {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let occurrences = Occurrences::of(cx);
        let text = cx.tree().text();
        for field in cx.nodes_of(FIELD_DECL) {
            if !crate::decl::annotated(field, "Rule") && !crate::decl::annotated(field, "ClassRule") {
                continue;
            }
            let ty = crate::scope::type_child(field).and_then(crate::decl::simple_name);
            if !matches!(ty, Some(b"TemporaryFolder" | b"ExpectedException" | b"TestName")) {
                continue;
            }
            for name in field.children().filter(|d| d.kind() == DECLARATOR).filter_map(|d| d.child(NAME)) {
                if occurrences.count(text, name.text()) <= 1 {
                    found.push(name);
                }
            }
        }
        for name in found {
            cx.report(name, "this rule is declared but never used").emit();
        }
    }
}

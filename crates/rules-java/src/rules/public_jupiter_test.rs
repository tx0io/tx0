use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{MODIFIERS, PUBLIC_KW};

use super::test_code::{imports_from, test_methods};

/// `JUnit` 5 finds test methods that are package-private, so `public` on them only widens
/// their visibility for no reader.
///
/// Reported is a public test method in a file that imports `org.junit.jupiter`. The fix
/// removes `public`.
pub(crate) struct PublicJupiterTest(RuleInfo);

impl PublicJupiterTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-jupiter-test",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a JUnit 5 test method is public, which JUnit 5 does not need",
        ))
    }
}

impl Default for PublicJupiterTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicJupiterTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "org.junit.jupiter") {
            return;
        }
        let mut found = Vec::new();
        for method in test_methods(cx) {
            if let Some(keyword) =
                method.child(MODIFIERS).and_then(|m| m.child_tokens().find(|t| t.kind() == PUBLIC_KW))
            {
                let after = keyword.next_token().map_or(keyword.text_range().end, |n| n.text_range().start);
                found.push((keyword, after));
            }
        }
        for (keyword, after) in found {
            let range = keyword.text_range();
            let edit = Edit { span: Span::new(range.start, after), replacement: String::new() };
            let symbol = crate::symbol(keyword.parent());
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                "JUnit 5 does not need test methods to be public",
            )
            .fix(Applicability::Safe, "remove public", vec![edit])
            .emit();
        }
    }
}

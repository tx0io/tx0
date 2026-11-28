use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_syntax::TriviaClass;

/// Before annotations, `TestNG` read its configuration from tags such as `@testng.test` in
/// documentation comments. Current versions ignore them, so the configuration has no
/// effect; annotations replace it.
///
/// Reported is a comment that holds `@testng.`.
pub(crate) struct JavadocTestTag(RuleInfo);

impl JavadocTestTag {
    pub(crate) fn new() -> Self {
        Self(info(
            "javadoc-test-tag",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a test is configured through `@testng.` tags in a comment, which current TestNG no longer reads",
        ))
    }
}

impl Default for JavadocTestTag {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JavadocTestTag {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testng.") {
            return;
        }
        let tree = cx.tree();
        let mut found = Vec::new();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for i in 0..count {
            let token = tree.token(tx0_syntax::TokenId(i));
            for piece in token.leading_trivia() {
                if piece.class() == TriviaClass::Comment && piece.text().windows(8).any(|w| w == b"@testng.")
                {
                    let range = piece.text_range();
                    found.push((Span::new(range.start, range.end), token));
                }
            }
        }
        for (span, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(span, symbol, "TestNG no longer reads configuration from comments").emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_syntax::TriviaClass;

/// Projects that publish their sources usually state the copyright and license at the top
/// of every file, so that a file copied on its own still carries them.
///
/// Reported is a file whose comments before the first token mention none of `copyright`,
/// `license`, `licence` or `SPDX`, in any case.
pub(crate) struct MissingLicenseHeader(RuleInfo);

impl MissingLicenseHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-license-header",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file does not start with a comment that names its copyright or license",
        ))
    }
}

impl Default for MissingLicenseHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingLicenseHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if tree.tokens().is_empty() {
            return;
        }
        let first = tree.token(tx0_syntax::TokenId(0));
        if first.text().is_empty() {
            return;
        }
        let stated = first.leading_trivia().filter(|p| p.class() == TriviaClass::Comment).any(|p| {
            let lower = p.text().to_ascii_lowercase();
            [&b"copyright"[..], b"license", b"licence", b"spdx"]
                .iter()
                .any(|w| lower.windows(w.len()).any(|x| x == *w))
        });
        if stated {
            return;
        }
        let range = first.text_range();
        let symbol = crate::symbol(first.parent());
        cx.report_span(
            Span::new(range.start, range.end),
            symbol,
            "this file has no copyright or license header",
        )
        .emit();
    }
}

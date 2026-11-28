use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Tools that process files line by line expect the last line to end with a line break,
/// and adding a line to a file without one changes its last line too in diffs.
///
/// Reported are files that are not empty and do not end with a line break.
pub(crate) struct NoNewlineAtEnd(RuleInfo);

impl NoNewlineAtEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "no-newline-at-end",
            Tier::Strict,
            Level::Note,
            &["style"],
            "the file does not end with a line break",
        ))
    }
}

impl Default for NoNewlineAtEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoNewlineAtEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if text.is_empty() || text.ends_with('\n') {
            return;
        }
        let (Ok(end), Ok(start)) = (u32::try_from(text.len()), u32::try_from(text.trim_end().len())) else {
            return;
        };
        cx.report_span(
            tx0_diagnostics::Span::new(start.min(end.saturating_sub(1)), end),
            String::new(),
            "this file does not end with a line break",
        )
        .emit();
    }
}

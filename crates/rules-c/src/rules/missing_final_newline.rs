use super::info;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// Before C11, a source file that does not end in a newline had undefined behaviour, and
/// some tools still drop or merge its last line; diffs mark it, too.
pub(crate) struct MissingFinalNewline(RuleInfo);

impl MissingFinalNewline {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-final-newline",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a source file does not end with a newline",
        ))
    }
}

impl Default for MissingFinalNewline {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingFinalNewline {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if text.is_empty() || text.ends_with('\n') {
            return;
        }
        let end = u32::try_from(text.len()).unwrap_or(u32::MAX);
        let start = text.trim_end_matches(|c: char| c != '\n').len();
        let start = u32::try_from(start).unwrap_or(end);
        cx.report_span(
            tx0_diagnostics::Span::new(start, end),
            String::new(),
            "the file does not end with a newline",
        )
        .emit();
    }
}

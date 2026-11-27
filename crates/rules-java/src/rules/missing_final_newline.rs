use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};

/// A text file whose last line has no line break trips up tools that read lines: `cat`
/// joins it with the next output, and a diff marks the line as changed when one is added.
///
/// The fix adds the line break.
pub(crate) struct MissingFinalNewline(RuleInfo);

impl MissingFinalNewline {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-final-newline",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the file does not end with a line break, so its last line is not a complete line",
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
        let Ok(end) = u32::try_from(text.len()) else { return };
        let start = u32::try_from(text.trim_end().len()).unwrap_or(end).min(end.saturating_sub(1));
        let edit = Edit { span: Span::new(end, end), replacement: "\n".to_owned() };
        cx.report_span(Span::new(start, end), String::new(), "the file ends without a line break")
            .fix(Applicability::Safe, "add a line break at the end", vec![edit])
            .emit();
    }
}

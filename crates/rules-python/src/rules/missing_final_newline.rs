use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// POSIX tools expect every line to end with a line break; without one at the end of a file,
/// `cat` runs the next output into the last line and diffs show a "No newline at end of
/// file" change. The fix adds the line break and is safe.
pub(crate) struct MissingFinalNewline(RuleInfo);

impl MissingFinalNewline {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-final-newline",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a file does not end with a line break",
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
        let start = u32::try_from(text.rfind('\n').map_or(0, |n| n + 1)).unwrap_or(end);
        let edit = Edit { span: Span::new(end, end), replacement: "\n".to_owned() };
        cx.report_span(Span::new(start, end), String::new(), "the file does not end with a line break")
            .fix(Applicability::Safe, "add a line break", vec![edit])
            .emit();
    }
}

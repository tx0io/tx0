use tx0_config::{RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::limited;
use crate::text::Lines;

/// A very long module mixes many concerns and is hard to find one's way in. Its length is
/// the number of lines that hold code, without blank lines and lines with only comments.
/// Stubs are not measured. The finding is at the start of the file.
///
/// The limit is the parameter `max`, 1000 lines by default.
pub(crate) struct FileLength(RuleInfo);

impl FileLength {
    pub(crate) fn new() -> Self {
        Self(limited(
            "file-length",
            Tier::Strict,
            "a module has more lines of code than the limit",
            "max",
            1000,
            "the most lines of code a module may have",
        ))
    }
}

impl Default for FileLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().rsplit_once('.').is_some_and(|(_, extension)| extension == "pyi") {
            return;
        }
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        // A file cannot have more lines of code than lines.
        let lines = Lines::of(cx);
        if lines.count() <= limit {
            return;
        }
        let length = lines.code_lines(0, u32::try_from(cx.text().len()).unwrap_or(u32::MAX));
        if length <= limit {
            return;
        }
        cx.report_span(
            Span::new(0, 0),
            String::new(),
            format!("this module has {length} lines of code, more than the limit of {limit}"),
        )
        .note("split it into modules by concern")
        .emit();
    }
}

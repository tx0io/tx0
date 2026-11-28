use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::{info, shape};

/// A very long file usually holds several concerns that would be easier to find, review
/// and change as modules of their own.
///
/// The length is the number of lines that hold code: blank lines and lines with only
/// comments do not count. The finding points at the start of the file. The limit is the
/// parameter `max` (1000 lines by default).
pub(crate) struct FileLength(RuleInfo);

impl FileLength {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "file-length",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 1000, "the most lines of code a file may have")];
        Self(info)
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
        let max = shape::limit(cx, "max");
        let lines = shape::lines(cx);
        let length = shape::code_lines(&lines, cx.tree().root());
        if length > max {
            let message = format!("this file has {length} lines of code, more than {max}");
            cx.report_span(Span::new(0, 0), String::new(), message).emit();
        }
    }
}

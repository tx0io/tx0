use tx0_c::kind::TRANSLATION_UNIT;
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info_with;

/// A very long file holds many unrelated things and is hard to find one's way in. Lines
/// that hold code count, and the maximum is the parameter `max`, 2000 by default.
pub(crate) struct FileLength(RuleInfo);

impl FileLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "file-length",
            Tier::Strict,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
            &[("max", 2000, "the most lines with code a file may have")],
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
        let max = cx.integer("max");
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        if super::surely_within(cx.text(), unit, max) {
            return;
        }
        let lines = super::code_lines(cx.text(), unit);
        if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
            return;
        }
        let Some(first) = unit.first_child() else { return };
        let Some(token) = first.first_token() else { return };
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            format!("the file has {lines} lines of code, more than {max}"),
        )
        .note("split it into files that each hold one part")
        .emit();
    }
}

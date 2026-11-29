use tx0_config::{RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info_with;

/// Very long lines are hard to read and to compare in reviews. The maximum is the
/// parameter `max`, 200 characters by default; lines of data, such as long `INSERT`
/// value lists, count too, but only the first long line of a file is reported.
pub(crate) struct LineLength(RuleInfo);

impl LineLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "line-length",
            Tier::Strict,
            &["style"],
            "a line is longer than the configured maximum",
            &[("max", 200, "the most characters a line may have")],
        ))
    }
}

impl Default for LineLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LineLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut offset = 0usize;
        let mut long = None;
        let mut count = 0;
        for line in cx.text().split_inclusive('\n') {
            let content = line.trim_end_matches(['\n', '\r']);
            // A character takes at least one byte.
            let length = if content.len() <= max { content.len() } else { content.chars().count() };
            if length > max {
                count += 1;
                long.get_or_insert((offset, line.trim_end_matches(['\n', '\r']).len(), length));
            }
            offset += line.len();
        }
        if let Some((start, bytes, length)) = long {
            let start32 = u32::try_from(start).unwrap_or(u32::MAX);
            let end32 = u32::try_from(start + bytes).unwrap_or(u32::MAX);
            let message = format!(
                "this line has {length} characters, more than {max} ({count} such lines in the file)"
            );
            cx.report_span(Span::new(start32, end32), String::new(), message).emit();
        }
    }
}

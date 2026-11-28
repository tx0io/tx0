use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info_with;

/// Long lines have to be scrolled or wrapped to be read, and make side-by-side diffs hard.
/// Lines of imports and the package header, and lines that hold a URL, are left out. The
/// maximum is the parameter `max`, 120 characters by default.
pub(crate) struct LongLine(RuleInfo);

impl LongLine {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-line",
            Tier::Strict,
            &["style"],
            "a line is longer than the configured maximum",
            &[("max", 120, "the most characters a line may have")],
        ))
    }
}

impl Default for LongLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let text = cx.text();
        let mut offset = 0usize;
        let mut found = Vec::new();
        for line in text.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let content = line.trim_end_matches(['\n', '\r']);
            if content.len() <= max {
                continue;
            }
            let length = content.chars().count();
            let trimmed = content.trim_start();
            if length <= max
                || trimmed.starts_with("import ")
                || trimmed.starts_with("package ")
                || content.contains("://")
            {
                continue;
            }
            found.push((start, content.len(), length));
        }
        let tree = cx.tree();
        for (start, bytes, length) in found {
            let (Ok(start), Ok(end)) = (u32::try_from(start), u32::try_from(start + bytes)) else { continue };
            let token = tree.token_at_offset(start);
            cx.report_span(
                tx0_diagnostics::Span::new(start, end),
                crate::symbol(token.parent()),
                format!("the line has {length} characters, more than {max}"),
            )
            .emit();
        }
    }
}

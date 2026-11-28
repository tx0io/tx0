use tx0_config::{RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info_with;

/// A line longer than the maximum, 120 characters by default, which is the soft limit of
/// the common PHP coding standard: long lines are cut off in side-by-side diffs and hard
/// to read. The maximum is the parameter `max`.
pub(crate) struct LineLength(RuleInfo);

impl LineLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "line-length",
            Tier::Strict,
            &["style"],
            "a line is longer than the configured maximum",
            &[("max", 120, "the most characters a line may have")],
        ))
    }
}

impl Rule for LineLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut found = Vec::new();
        let mut offset = 0usize;
        for line in cx.text().split_inclusive('\n') {
            let content = line.trim_end_matches(['\n', '\r']);
            if content.len() > max {
                let count = content.chars().count();
                if count > max {
                    let start = u32::try_from(offset).unwrap_or(u32::MAX);
                    found.push((Span::new(start, start + u32::try_from(content.len()).unwrap_or(0)), count));
                }
            }
            offset += line.len();
        }
        for (span, count) in found {
            cx.report_span(span, String::new(), format!("this line has {count} characters, more than {max}"))
                .emit();
        }
    }
}

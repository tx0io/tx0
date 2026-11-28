use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;

/// Regions fold code away in the editor, which hides how long a type has grown instead of
/// splitting it. Types small enough not to need folding read better without them.
pub(crate) struct RegionDirective(RuleInfo);

impl RegionDirective {
    pub(crate) fn new() -> Self {
        Self(info(
            "region-directive",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "code is grouped with `#region`",
        ))
    }
}

impl Default for RegionDirective {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegionDirective {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["#region"]) {
            return;
        }
        let text = cx.text();
        let mut offset = 0usize;
        let mut found = Vec::new();
        for line in text.split_inclusive('\n') {
            let trimmed = line.trim_start();
            if trimmed.starts_with("#region") {
                let start = offset + (line.len() - trimmed.len());
                let end = start + trimmed.trim_end().len();
                found.push((start, end));
            }
            offset += line.len();
        }
        for (start, end) in found {
            let (Ok(start), Ok(end)) = (u32::try_from(start), u32::try_from(end)) else { continue };
            if crate::syntax::inside_token(cx, start) {
                continue;
            }
            cx.report_span(Span::new(start, end), String::new(), "code is folded away with `#region`").emit();
        }
    }
}

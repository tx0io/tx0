use tx0_config::{RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info_with;
use crate::syntax::code_lines;

/// A very long script is hard to review and to change safely; splitting it by object or by
/// step helps. Lines that hold code count. The maximum is the parameter `max`, 3000 by
/// default.
pub(crate) struct FileLength(RuleInfo);

impl FileLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "file-length",
            Tier::Strict,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
            &[("max", 3000, "the most lines of code a file may have")],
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
        let lines = code_lines(cx.text(), cx.tree().root());
        if i64::try_from(lines).unwrap_or(i64::MAX) > max {
            cx.report_span(
                Span::new(0, 0),
                String::new(),
                format!("this file has {lines} lines of code, more than {max}"),
            )
            .emit();
        }
    }
}

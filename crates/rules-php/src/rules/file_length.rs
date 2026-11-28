use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info_with;
use super::metrics::code_lines;

/// A long file holds too much to keep in mind and usually several things that belong
/// apart. The length is the number of lines that hold code; the maximum is the parameter
/// `max`, 1000 by default.
pub(crate) struct FileLength(RuleInfo);

impl FileLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "file-length",
            Tier::Strict,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
            &[("max", 1000, "the most lines with code a file may have")],
        ))
    }
}

impl Rule for FileLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let root = cx.tree().root();
        let lines = code_lines(cx, root);
        if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
            return;
        }
        let Some(first) = root.first_child() else { return };
        cx.report(first, format!("the file has {lines} lines of code, more than {max}"))
            .note("split it into files that each hold one thing")
            .emit();
    }
}

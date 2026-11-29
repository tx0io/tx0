use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::code_lines;

/// A very long file usually holds several concerns that could live and change apart. Lines
/// of code are lines with at least one token. The maximum is the parameter `max_lines`, 1000
/// by default.
pub(crate) struct LongFile(RuleInfo);

impl LongFile {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-file",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
        );
        info.params = vec![Param::new(
            "max_lines",
            ParamValue::Integer(1000),
            "the most lines of code a file may have",
        )];
        Self(info)
    }
}

impl Default for LongFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        // No more lines can hold code than the text has lines; counting its line breaks is
        // cheaper than walking the tokens.
        #[allow(clippy::naive_bytecount, reason = "no crates; the compiler vectorizes this count")]
        let breaks = cx.text().as_bytes().iter().filter(|b| **b == b'\n').count();
        if breaks < max {
            return;
        }
        let root = cx.tree().root();
        let lines = code_lines(cx.text(), root);
        if lines > max {
            let start = root.first_token().map_or(0, |t| t.text_range().start);
            cx.report_span(
                tx0_diagnostics::Span::new(start, start),
                String::new(),
                format!("this file has {lines} lines of code, more than {max}"),
            )
            .emit();
        }
    }
}

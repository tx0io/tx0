use tx0_config::{RuleInfo, Tier};
use tx0_python::kind::FUNCTION_DEF;
use tx0_rule::{Context, Rule, Triggers};

use super::limited;
use crate::metrics::{name_of, name_span};
use crate::text::Lines;

/// A long function does many things, and is hard to read, name and test as one. Its
/// length is the number of lines that hold code, from the `def` line to the end of the
/// body, without blank lines and lines with only comments. Nested functions count
/// towards the function around them, and are also measured on their own.
///
/// The limit is the parameter `max`, 80 lines by default.
pub(crate) struct FunctionLength(RuleInfo);

impl FunctionLength {
    pub(crate) fn new() -> Self {
        Self(limited(
            "function-length",
            Tier::Strict,
            "a function exceeds the configured count of code lines",
            "max",
            80,
            "the most lines of code a function may have",
        ))
    }
}

impl Default for FunctionLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut lines = None;
        for def in cx.nodes_of(FUNCTION_DEF) {
            // A function cannot have more lines of code than lines, and a line of code takes
            // at least two bytes, a character and the line end.
            let span = def.text_range();
            if ((span.end - span.start) / 2) as usize <= limit {
                continue;
            }
            let lines = lines.get_or_insert_with(|| Lines::of(cx));
            if lines.line_of(span.end.saturating_sub(1)) - lines.line_of(span.start) < limit {
                continue;
            }
            let length = lines.code_lines(span.start, span.end);
            if length <= limit {
                continue;
            }
            let name = name_of(def);
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{name}` has {length} lines of code, more than the limit of {limit}"),
            )
            .note("split it into smaller functions")
            .emit();
        }
    }
}

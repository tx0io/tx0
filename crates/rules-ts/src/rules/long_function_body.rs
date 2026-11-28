use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};

/// A long function is hard to take in at once and usually does several things that could
/// be named and tested apart.
///
/// The length is the number of lines of the body, from its opening brace to its closing
/// one, that hold code: blank lines and lines with only comments do not count. A nested function counts toward the length of the function around
/// it, since it is part of what a reader has to go through, and is also measured on its
/// own. The limit is the parameter `max` (80 lines by default).
pub(crate) struct LongFunctionBody(RuleInfo);

impl LongFunctionBody {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-function-body",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function body spans more lines than the configured maximum",
        );
        info.params =
            vec![shape::integer_param("max", 80, "the most lines of code a function body may have")];
        Self(info)
    }
}

impl Default for LongFunctionBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongFunctionBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let lines = shape::lines(cx);
        let functions: Vec<_> = shape::functions(cx).collect();
        for function in functions {
            let Some(body) = shape::body(function) else { continue };
            let length = shape::code_lines(&lines, body);
            if length <= max {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message =
                format!("{} has {length} lines of code, more than {max}", shape::function_label(function));
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}

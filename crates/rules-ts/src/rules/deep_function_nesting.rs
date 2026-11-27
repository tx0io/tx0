use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};

/// Functions nested in functions nested in functions, as in a pyramid of callbacks, keep
/// every enclosing scope in play and push the code to the right. Named functions at a
/// shallower level, or `async` and `await`, usually read better.
///
/// The level of a function is the number of functions around it plus one, so a function
/// at the top of a file is at level one. Class bodies do not count as a level of their
/// own; their methods are functions. The function that first goes past the limit is
/// reported, and functions inside it are not. The limit is the parameter `max` (5 by
/// default).
pub(crate) struct DeepFunctionNesting(RuleInfo);

impl DeepFunctionNesting {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "deep-function-nesting",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "functions are nested inside each other deeper than the configured maximum",
        );
        info.params =
            vec![shape::integer_param("max", 5, "the deepest level at which a function may be defined")];
        Self(info)
    }
}

impl Default for DeepFunctionNesting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeepFunctionNesting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let functions: Vec<_> = shape::functions(cx).collect();
        for function in functions {
            let outer = function.ancestors().filter(|a| shape::is_function(*a)).count();
            if outer != max {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message =
                format!("{} is nested inside {max} other functions", shape::function_label(function));
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}

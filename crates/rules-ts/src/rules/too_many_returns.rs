use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::RETURN_STMT;

use super::{info, shape};

/// A function that returns from many places is hard to follow: to know what it gives back,
/// a reader has to find every exit and the conditions that lead to it.
///
/// Every `return` statement of the function counts, without those of nested functions.
/// Guard clauses at the top of a function are a common and readable style, which is why
/// this is a strict rule and the limit is generous. The limit is the parameter `max` (5 by
/// default).
pub(crate) struct TooManyReturns(RuleInfo);

impl TooManyReturns {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "too-many-returns",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a function has more `return` statements than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 5, "the most `return` statements in a function")];
        Self(info)
    }
}

impl Default for TooManyReturns {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyReturns {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let functions: Vec<_> = shape::functions(cx).collect();
        for function in functions {
            let Some(body) = shape::body(function) else { continue };
            let mut count = 0;
            shape::walk(body, &shape::is_function, &mut |n| count += usize::from(n.kind() == RETURN_STMT));
            if count <= max {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message =
                format!("{} returns from {count} places, more than {max}", shape::function_label(function));
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}

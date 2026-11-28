use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{DECORATOR, PARAM, PARAM_LIST, THIS_KW};

use super::{info, shape};

/// A function with many parameters is hard to call correctly: arguments of the same type
/// are easily swapped, and every caller has to know them all. An options object or a
/// smaller function usually reads better.
///
/// Every parameter counts, including a rest parameter and those with default values,
/// except a TypeScript `this` parameter, which callers do not pass, and parameters with a
/// decorator, which a dependency injection framework passes rather than a caller. Overload signatures
/// and declarations without a body are not reported, only the implementation. The limit
/// is the parameter `max` (7 by default).
pub(crate) struct ParameterCount(RuleInfo);

impl ParameterCount {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "parameter-count",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function takes more parameters than the configured maximum",
        );
        info.params = vec![shape::integer_param("max", 7, "the most parameters a function may take")];
        Self(info)
    }
}

impl Default for ParameterCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let functions: Vec<_> = shape::functions(cx).collect();
        for function in functions {
            let Some(list) = function.child(PARAM_LIST) else { continue };
            let count = list
                .children()
                .filter(|p| p.kind() == PARAM && p.first_token().is_none_or(|t| t.kind() != THIS_KW))
                .filter(|p| p.child(DECORATOR).is_none())
                .count();
            if count <= max {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message =
                format!("{} takes {count} parameters, more than {max}", shape::function_label(function));
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}

use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::metrics::{name_span, weighted};

use super::info_with;

/// Branches inside branches are harder to read than the same number one after another. This
/// rule weighs each `if`, `for`, `while`, `except`, `match`, conditional expression and
/// comprehension by its depth: it adds one, plus one for each of these structures and each
/// lambda that encloses it in the function. `elif` and `else` add one each, and so does each
/// chain of the same boolean operator, so `a and b and c` adds one and `a and b or c` two.
/// Functions defined inside are measured on their own.
pub(crate) struct NestingWeightedComplexity(RuleInfo);

impl NestingWeightedComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-weighted-complexity",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a function's branches and loops, weighted by how deep they nest, exceed the configured limit",
            &[(
                "max",
                ParamValue::Integer(25),
                "the highest nesting-weighted complexity a function may have",
            )],
        ))
    }
}

impl Default for NestingWeightedComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestingWeightedComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for function in cx.nodes_of(FUNCTION_DEF) {
            let value = weighted(function);
            if i64::from(value) <= max {
                continue;
            }
            let span = name_span(function);
            let name = function
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            cx.report_span(
                span,
                crate::symbol(function),
                format!("`{name}` has a nesting-weighted complexity of {value}, more than {max}"),
            )
            .emit();
        }
    }
}

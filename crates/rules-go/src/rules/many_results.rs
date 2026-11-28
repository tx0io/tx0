use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, RESULT};
use tx0_rule::{Context, Rule};

use super::info;

/// `func parse(s string) (string, int, int, bool, error)`: every caller has to name each
/// result in the right order, and a change to one of them touches every call. A struct
/// with named fields keeps the results together and says what each one is.
///
/// Reported are functions and methods with more results than the parameter
/// `max_results`, 3 by default.
pub(crate) struct ManyResults(RuleInfo);

impl ManyResults {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "many-results",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function returns more results than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_results".to_owned(),
            default: ParamValue::Integer(3),
            description: "the most results a function may return".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ManyResults {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyResults {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_results")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(result) = function.child(RESULT) else { continue };
            let count: usize = result
                .children()
                .filter(|d| d.kind() == PARAM_DECL)
                .map(|d| d.child_tokens().filter(|t| t.kind() == IDENT).count().max(1))
                .sum();
            if count > max {
                cx.report(result, format!("the function returns {count} results, more than {max}"))
                    .note("return a struct with named fields")
                    .emit();
            }
        }
    }
}

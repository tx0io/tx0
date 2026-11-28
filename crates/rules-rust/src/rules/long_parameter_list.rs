use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::*;

use super::info;
use crate::syntax::item_name;

/// A call with many arguments is hard to read and easy to get wrong: arguments of the same
/// type can be swapped without the compiler noticing. A struct of options, or splitting the
/// function, keeps calls readable. `self` does not count, and closures are not checked,
/// since their signatures are often fixed by what they are passed to. The maximum is the
/// parameter `max_parameters`, 7 by default.
pub(crate) struct LongParameterList(RuleInfo);

impl LongParameterList {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-parameter-list",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function takes more parameters than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_parameters".to_owned(),
            default: ParamValue::Integer(7),
            description: "the most parameters a function may take".to_owned(),
        }];
        Self(info)
    }
}

impl Default for LongParameterList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongParameterList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_parameters")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FN) {
            let Some(params) = function.child(PARAM_LIST) else { continue };
            let count = params.children().filter(|p| p.kind() == PARAM).count();
            if count > max {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(params, format!("`{name}` takes {count} parameters, more than {max}"))
                    .note("group related parameters in a struct, or split the function")
                    .emit();
            }
        }
    }
}

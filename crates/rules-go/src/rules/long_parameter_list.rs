use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// A call with many arguments is hard to read and easy to get wrong: arguments of the same
/// type can be swapped without the compiler noticing, and every new option changes every
/// caller. A struct of options, or splitting the function, keeps calls readable.
///
/// Every declared parameter counts, named or not, and the receiver of a method does not.
/// Function literals are not checked, since their signatures are often fixed by what they
/// are passed to. The maximum is the parameter `max_parameters`, 7 by default.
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_parameters")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(params) = function.child(PARAM_LIST) else { continue };
            let count: usize = params
                .children()
                .filter(|p| p.kind() == PARAM_DECL)
                .map(|p| p.child_tokens().filter(|t| t.kind() == IDENT).count().max(1))
                .sum();
            if count > max {
                let name = function
                    .child_token(IDENT)
                    .map_or_else(String::new, |t| String::from_utf8_lossy(t.text()).into_owned());
                cx.report(params, format!("`{name}` takes {count} parameters, more than {max}"))
                    .note("group related parameters in a struct, or split the function")
                    .emit();
            }
        }
    }
}

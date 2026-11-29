use tx0_c::kind::{FUNCTION_DEF, PARAM};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{defined_name, info_with};
use crate::syntax::DECLARATORS;
use crate::types::definition_params;

/// A function with many parameters is hard to call correctly, since arguments of the same
/// type are easily swapped; a struct that groups them names each one. Only definitions are
/// counted, and the maximum is the parameter `max`, 7 by default.
pub(crate) struct TooManyParameters(RuleInfo);

impl TooManyParameters {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-parameters",
            Tier::All,
            &["maintainability"],
            "a function takes more parameters than the configured maximum",
            &[("max", 7, "the most parameters a function may take")],
        ))
    }
}

impl Default for TooManyParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(declarator) = def.children().find(|c| DECLARATORS.contains(&c.kind())) else { continue };
            let Some(params) = definition_params(declarator) else { continue };
            let count = params.children().filter(|p| p.kind() == PARAM).count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` takes {count} parameters, more than {max}"))
                .note("group related parameters in a struct")
                .emit();
        }
    }
}

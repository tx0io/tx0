use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{PARAM, PARAM_LIST};

use super::info_with;
use crate::syntax::routine_name;

/// A routine with many parameters is hard to call correctly, since arguments are easily
/// swapped. The maximum is the parameter `max`, 10 by default.
pub(crate) struct ParameterCount(RuleInfo);

impl ParameterCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "parameter-count",
            Tier::Strict,
            &["maintainability"],
            "a routine takes more parameters than the configured maximum",
            &[("max", 10, "the most parameters a routine may take")],
        ))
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
        let max = cx.integer("max");
        for list in cx.nodes_of(PARAM_LIST) {
            let count = list.children().filter(|p| p.kind() == PARAM).count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some(routine) = list.parent() else { continue };
            let Some((name, at)) = routine_name(routine) else { continue };
            super::report(cx, at, format!("`{name}` takes {count} parameters, more than {max}")).emit();
        }
    }
}

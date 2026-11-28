use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::{MODIFIERS, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use super::info_with;
use super::metrics::functions;

/// A function with many parameters is hard to call correctly, since arguments of the
/// same type are easily swapped, and often does too much. Promoted constructor
/// parameters declare properties and are not counted. The maximum is the parameter
/// `max`, 7 by default.
pub(crate) struct ParameterCount(RuleInfo);

impl ParameterCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "parameter-count",
            Tier::Strict,
            &["maintainability"],
            "a function has more parameters than the configured maximum",
            &[("max", 7, "the most parameters a function may have")],
        ))
    }
}

impl Rule for ParameterCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for (function, name, at) in functions(cx) {
            let Some(list) = function.child(PARAM_LIST) else { continue };
            let count = list.children().filter(|p| p.kind() == PARAM && p.child(MODIFIERS).is_none()).count();
            if i64::try_from(count).unwrap_or(i64::MAX) > max {
                found.push((at, name, count));
            }
        }
        for (at, name, count) in found {
            cx.report(at, format!("{name} has {count} parameters, more than {max}"))
                .note("group related parameters into an object")
                .emit();
        }
    }
}

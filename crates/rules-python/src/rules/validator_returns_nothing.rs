use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{RAISE_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};

use crate::api::functions_decorated;
use crate::defs::{body, own_nodes};
use crate::metrics::name_span;

use super::info;

/// The value a field validator returns replaces the field's value. A validator that only
/// checks and raises, but falls off its end, makes every valid input `None`. It returns the
/// value it was given, changed or not.
pub(crate) struct ValidatorReturnsNothing(RuleInfo);

impl ValidatorReturnsNothing {
    pub(crate) fn new() -> Self {
        Self(info(
            "validator-returns-nothing",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Pydantic validator never returns a value, so the field is set to `None`",
        ))
    }
}

impl Default for ValidatorReturnsNothing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ValidatorReturnsNothing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("validator") {
            return;
        }
        let mut scopes = None;
        let names = [
            "pydantic.field_validator",
            "pydantic.validator",
            "pydantic.functional_validators.field_validator",
        ];
        for def in functions_decorated(cx, &mut scopes, &names) {
            let returns = own_nodes(def).any(|n| n.kind() == RETURN_STMT && n.first_child().is_some());
            let statements = body(def);
            let only_raises = statements.last().is_some_and(|s| s.kind() == RAISE_STMT);
            let stub =
                statements.iter().all(|s| s.kind() == tx0_python::kind::PASS_STMT || s.text() == b"...");
            if !returns && !only_raises && !stub {
                cx.report_span(
                    name_span(def),
                    crate::symbol(def),
                    "this validator returns nothing, so the field becomes `None`",
                )
                .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, keyword};
use crate::syntax::string_value;

use super::info;

/// `json_schema_input_type` describes what a validator accepts before the field's own
/// validation, so it applies to `before`, `plain` and `wrap` validators. An `after` validator
/// sees the already validated type, and Pydantic rejects the combination.
pub(crate) struct ValidatorInputTypeAfter(RuleInfo);

impl ValidatorInputTypeAfter {
    pub(crate) fn new() -> Self {
        Self(info(
            "validator-input-type-after",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Pydantic `field_validator` in `after` mode is given `json_schema_input_type`, which only the other modes accept",
        ))
    }
}

impl Default for ValidatorInputTypeAfter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ValidatorInputTypeAfter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("json_schema_input_type") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(
            cx,
            &mut scopes,
            &["pydantic.field_validator", "pydantic.functional_validators.field_validator"],
        ) {
            let Some(input) = keyword(call, b"json_schema_input_type") else { continue };
            let after = match keyword(call, b"mode") {
                None => true,
                Some(mode) => string_value(mode).is_some_and(|v| v.value == b"after"),
            };
            if after {
                let arg = input.parent().unwrap_or(input);
                cx.report(arg, "`json_schema_input_type` does not apply to an `after` validator").emit();
            }
        }
    }
}

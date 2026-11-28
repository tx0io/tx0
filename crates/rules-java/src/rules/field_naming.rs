use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::{constant_fields, info_with, naming_param, report_names};

/// The names of fields that are not `static final` are checked against the parameter
/// `pattern`, by default `[a-z][a-zA-Z0-9]*`, lower camel case. Constants have a rule of
/// their own, and `static final` fields of other types, such as loggers, are named either
/// way in common practice and are left alone.
pub(crate) struct FieldNaming(RuleInfo);

impl FieldNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "field-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the name of a field does not match the configured pattern",
            &naming_param("[a-z][a-zA-Z0-9]*"),
        ))
    }
}

impl Default for FieldNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FieldNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = constant_fields(cx, false);
        report_names(cx, "field", names);
    }
}

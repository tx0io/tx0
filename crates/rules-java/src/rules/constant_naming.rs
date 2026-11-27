use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::{constant_fields, info_with, naming_param, report_names};

/// Constants named in upper case stand out from variables. The names of constants, the
/// `static final` fields of a primitive type or `String` and the fields of interfaces, are
/// checked against the parameter `pattern`, by default `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*`.
///
/// `serialVersionUID` and `serialPersistentFields` are named by the serialization API and
/// left alone.
pub(crate) struct ConstantNaming(RuleInfo);

impl ConstantNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "constant-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the name of a constant does not match the configured pattern",
            &naming_param("[A-Z][A-Z0-9]*(_[A-Z0-9]+)*"),
        ))
    }
}

impl Default for ConstantNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = constant_fields(cx, true);
        report_names(cx, "constant", names);
    }
}

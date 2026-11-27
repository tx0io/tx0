use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{NAME, TYPE_PARAM};
use tx0_rule::{Context, Rule};

use super::support::{info_with, naming_param, report_names};

/// Type parameters written as single capitals, as `T`, `K` and `V`, cannot be mistaken for
/// classes. Their names are checked against the parameter `pattern`, by default
/// `[A-Z][A-Z0-9]*`: upper case letters and digits.
pub(crate) struct TypeParameterNaming(RuleInfo);

impl TypeParameterNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "type-parameter-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the name of a type parameter does not match the configured pattern",
            &naming_param("[A-Z][A-Z0-9]*"),
        ))
    }
}

impl Default for TypeParameterNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeParameterNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = cx.nodes_of(TYPE_PARAM).filter_map(|p| p.child(NAME)).collect();
        report_names(cx, "type parameter", names);
    }
}

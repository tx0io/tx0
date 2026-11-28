use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ANNOTATION_TYPE_DECL, CLASS_DECL, ENUM_DECL, INTERFACE_DECL, NAME, RECORD_DECL};
use tx0_rule::{Context, Rule};

use super::support::{info_with, naming_param, report_names};

/// The names of classes, interfaces, enums, records and annotation interfaces are checked
/// against the parameter `pattern`, by default `[A-Z][a-zA-Z0-9]*`, upper camel case.
pub(crate) struct TypeNaming(RuleInfo);

impl TypeNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "type-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class, interface, enum or record name does not match the configured pattern",
            &naming_param("[A-Z][a-zA-Z0-9]*"),
        ))
    }
}

impl Default for TypeNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut names: Vec<_> = [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter_map(|d| d.child(NAME))
            .collect();
        names.sort_by_key(|n| n.id());
        report_names(cx, "type", names);
    }
}

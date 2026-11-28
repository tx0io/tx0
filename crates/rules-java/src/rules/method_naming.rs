use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use super::support::{annotated, info_with, naming_param, report_names};

/// Names that follow one convention can be read at a glance as what they are. Method names
/// are checked against the parameter `pattern`, by default `[a-z][a-zA-Z0-9]*`, the
/// lower camel case of the Java libraries.
///
/// Methods marked `@Override` take their name from the method they override and are left
/// alone. See the module documentation of the pattern language for what a pattern may
/// contain: classes, groups, alternatives and repetitions, matched against the whole name.
pub(crate) struct MethodNaming(RuleInfo);

impl MethodNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "method-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method name does not match the configured pattern",
            &naming_param("[a-z][a-zA-Z0-9]*"),
        ))
    }
}

impl Default for MethodNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = cx
            .nodes_of(METHOD_DECL)
            .filter(|m| !annotated(*m, &["Override"]))
            .filter_map(|m| m.child(NAME))
            .collect();
        report_names(cx, "method", names);
    }
}

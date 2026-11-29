use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, LOCAL_VAR_DECL, NAME, PARAM, RESOURCE, TYPE_PATTERN};
use tx0_rule::{Context, Rule};

use super::support::{info_with, naming_param, report_names};

/// The names of local variables and parameters, of methods, lambdas, `catch` clauses,
/// resources and patterns alike, are checked against the parameter `pattern`, by default
/// `[a-z][a-zA-Z0-9]*`, lower camel case. The unnamed variable `_` is left alone.
pub(crate) struct VariableNaming(RuleInfo);

impl VariableNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "variable-naming",
            Tier::All,
            Level::Warning,
            &["style"],
            "the name of a local variable or parameter does not match the configured pattern",
            &naming_param("[a-z][a-zA-Z0-9]*"),
        ))
    }
}

impl Default for VariableNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VariableNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let locals = cx
            .nodes_of(DECLARATOR)
            .filter(|d| d.parent().is_some_and(|p| p.kind() == LOCAL_VAR_DECL))
            .filter_map(|d| d.child(NAME));
        let others = [PARAM, RESOURCE, TYPE_PATTERN]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter_map(|d| d.child(NAME));
        let mut names: Vec<_> = locals.chain(others).collect();
        names.sort_by_key(|n| n.id());
        report_names(cx, "local", names);
    }
}

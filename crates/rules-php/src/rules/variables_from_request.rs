use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::VARIABLE_VARIABLE;
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::calls;

/// `extract($_POST)` and `$$_GET['name'] = ...`: turning request input into variable
/// names lets the sender set any variable of the function, such as a flag that says the
/// user is logged in. Read the values from the array by the keys that are expected.
pub(crate) struct VariablesFromRequest(RuleInfo);

impl VariablesFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "variables-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-621"],
            "request input chooses the names of variables",
        ))
    }
}

impl Rule for VariablesFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut sinks: Vec<_> = calls(cx)
            .filter(|c| c.name() == "extract" || c.name() == "import_request_variables")
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for var in cx.nodes_of(VARIABLE_VARIABLE) {
            if let Some(inner) = var.first_child() {
                sinks.push((var, inner));
            }
        }
        for (sink, arg) in sinks {
            report_input(cx, sink, arg, "variable names", "read the expected keys from the array instead");
        }
    }
}

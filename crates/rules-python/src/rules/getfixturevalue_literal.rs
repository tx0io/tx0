use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{is_constant_string, method_call, only_argument};

use super::info;

/// `getfixturevalue("db")` hides a dependency from the test's signature and from pytest's
/// planning of fixture scopes; asking for `db` as a parameter says the same up front. The
/// dynamic call is meant for names known only at run time.
pub(crate) struct GetfixturevalueLiteral(RuleInfo);

impl GetfixturevalueLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "getfixturevalue-literal",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "`request.getfixturevalue` is called with a fixed name, where the fixture could be a parameter",
        ))
    }
}

impl Default for GetfixturevalueLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetfixturevalueLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("getfixturevalue") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, b"getfixturevalue")) = method_call(call) else { continue };
            if only_argument(call).is_some_and(is_constant_string) {
                cx.report(call, "a fixture with a fixed name can be asked for as a parameter").emit();
            }
        }
    }
}

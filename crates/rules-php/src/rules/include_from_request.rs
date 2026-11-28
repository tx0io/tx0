use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::INCLUDE_EXPR;
use tx0_rule::{Context, Rule};

use super::{info, report_input};

/// `include $_GET['page'] . '.php'`: a file to include chosen by what the request sent
/// lets the sender run any PHP file on the server, or a remote one where URL includes are
/// allowed. Map the input to a fixed list of files instead.
pub(crate) struct IncludeFromRequest(RuleInfo);

impl IncludeFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "include-from-request",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-98"],
            "a file to include is chosen by request input",
        ))
    }
}

impl Rule for IncludeFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(INCLUDE_EXPR).collect::<Vec<_>>() {
            if let Some(path) = expr.first_child() {
                report_input(cx, expr, path, "the included file", "map the input to a fixed list of files");
            }
        }
    }
}

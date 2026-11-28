use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::call_name;

/// `OPENROWSET` and `OPENDATASOURCE` connect to another server with a connection string in
/// the query, often with a password in it, and need ad hoc distributed queries enabled on
/// the server. A linked server keeps the credentials out of the code.
pub(crate) struct AdHocRemoteQuery(RuleInfo);

impl AdHocRemoteQuery {
    pub(crate) fn new() -> Self {
        Self(info(
            "ad-hoc-remote-query",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-798"],
            "a query connects to another data source with `OPENROWSET` or `OPENDATASOURCE`",
        ))
    }
}

impl Default for AdHocRemoteQuery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AdHocRemoteQuery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if call_name(call).is_some_and(|n| n == "openrowset" || n == "opendatasource") {
                super::report(cx, call, "an ad hoc connection string in the query; use a linked server")
                    .emit();
            }
        }
    }
}

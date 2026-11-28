use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{METHOD_CALL, STATIC_CALL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{info, report_input};
use crate::syntax::{Call, calls, method_name};

/// `mysqli_query($db, "SELECT * FROM users WHERE id = $_GET[id]")`: an SQL query built
/// from what the request sent lets the sender change the query. The query functions of
/// the `mysqli`, `mysql`, `pg` and `sqlite` extensions, the `query`, `exec` and `prepare`
/// methods of PDO and similar objects, `WordPress`'s `$wpdb` methods and the raw-query
/// methods of Laravel's query builder are checked; values belong in bound parameters.
/// Input that a condition checked on the way, as a table prefix matched against a
/// pattern with `preg_match` before the query, and numbers put in with `%d` of
/// `sprintf`, do not count.
pub(crate) struct SqlFromRequest(RuleInfo);

impl SqlFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-89"],
            "an SQL query is built from request input",
        ))
    }
}

/// The query argument of a query function, by position.
fn query_arg<'a>(call: &Call<'a>) -> Option<SyntaxNode<'a>> {
    match call.name() {
        "mysqli_query" | "mysqli_real_query" | "mysqli_multi_query" | "mysqli_prepare" | "sqlsrv_query"
        | "odbc_exec" | "db2_exec" => call.arg(1),
        "mysql_query" | "mysql_unbuffered_query" | "sqlite_query" => call.arg(0),
        "pg_query" | "pg_send_query" => call.arg(call.arg_count().saturating_sub(1)),
        "pg_prepare" => call.arg(2),
        _ => None,
    }
}

const METHODS: [&str; 17] = [
    "query",
    "exec",
    "prepare",
    "multi_query",
    "real_query",
    "get_results",
    "get_row",
    "get_var",
    "get_col",
    "raw",
    "selectraw",
    "whereraw",
    "orwhereraw",
    "havingraw",
    "orderbyraw",
    "groupbyraw",
    "statement",
];

impl Rule for SqlFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut sinks: Vec<(SyntaxNode<'_>, SyntaxNode<'_>)> = Vec::new();
        for call in calls(cx) {
            if let Some(arg) = query_arg(&call) {
                sinks.push((call.node, arg));
            }
        }
        let methods: Vec<_> = [METHOD_CALL, STATIC_CALL].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for call in methods {
            let Some(name) = method_name(call) else { continue };
            if !METHODS.contains(&name.as_str()) {
                continue;
            }
            if let Some(arg) = call.children().last().and_then(tx0_syntax::SyntaxNode::first_child) {
                sinks.push((call, arg));
            }
        }
        for (call, arg) in sinks {
            report_input(cx, call, arg, "the SQL query", "use a prepared statement with bound parameters");
        }
    }
}

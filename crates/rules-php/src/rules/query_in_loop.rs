use tx0_rule::Context;

use super::loops::in_loop;
use crate::syntax::{calls, method_calls, variable_name};

rule! {
    /// A database query inside a loop: one round trip per element, which grows with the
    /// data and is the usual cause of slow pages. One query for all elements, with `IN`
    /// or a join, does the same in one trip. Query functions of `mysqli` and `pg`, and the
    /// query methods of PDO and `$wpdb`, are checked.
    QueryInLoop,
    "query-in-loop",
    Strict,
    Note,
    ["performance"],
    "a database query runs on every iteration of a loop",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for call in calls(cx) {
        if matches!(call.name(), "mysqli_query" | "pg_query" | "pg_query_params" | "sqlsrv_query")
            && in_loop(call.node)
        {
            found.push(call.node);
        }
    }
    for (call, name) in method_calls(cx) {
        let receiver = call.first_child().and_then(variable_name).unwrap_or_default();
        let database = matches!(receiver, "db" | "pdo" | "wpdb" | "conn" | "connection" | "dbh" | "mysqli");
        let query =
            matches!(name.as_str(), "query" | "get_results" | "get_row" | "get_var" | "get_col" | "exec");
        if database && query && in_loop(call) {
            found.push(call);
        }
    }
    found.sort_by_key(|n| n.text_range().start);
    for node in found {
        cx.report(node, "this query runs once per loop iteration")
            .note("query for all elements at once")
            .emit();
    }
}

use tx0_rule::Context;

use super::report_input;
use crate::syntax::{call_args, method_calls};

rule! {
    /// `$query->orderBy($request->input('sort'))`: query builders bind values, but not
    /// column names, which they put into the SQL as written; a column name from the
    /// request can carry SQL of its own. `orderBy`, `orderByDesc`, `groupBy`, `latest`
    /// and `oldest` are checked; map the input to a list of allowed columns.
    ColumnNameFromRequest,
    "column-name-from-request",
    Default,
    Error,
    ["security", "cwe-89"],
    "a column name in a query is taken from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("orderBy")
        && !cx.text().contains("groupBy")
        && !cx.text().contains("latest")
        && !cx.text().contains("oldest")
    {
        return;
    }
    let sinks: Vec<_> = method_calls(cx)
        .filter(|(_, n)| matches!(n.as_str(), "orderby" | "orderbydesc" | "groupby" | "latest" | "oldest"))
        .filter_map(|(call, _)| Some((call, call_args(call).next()?)))
        .collect();
    for (call, arg) in sinks {
        report_input(
            cx,
            call,
            arg,
            "a column name in the query",
            "map the input to a list of allowed columns",
        );
    }
}

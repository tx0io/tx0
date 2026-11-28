use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{call_args, method_calls, string_value, unparen, variable_name};

rule! {
    /// `$wpdb->prepare("SELECT * FROM t WHERE id = $id")`: `prepare` only escapes the
    /// values it receives as arguments for `%s`, `%d` and `%f`; a query without
    /// placeholders, or with the value pasted in, passes through unchanged, and `WordPress`
    /// warns about the call. Write placeholders and pass the values after the query.
    PrepareWithoutPlaceholders,
    "prepare-without-placeholders",
    Default,
    Error,
    ["security", "cwe-89"],
    "`$wpdb->prepare` is called without placeholders or values",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("prepare(") {
        return;
    }
    let mut found = Vec::new();
    for (call, name) in method_calls(cx) {
        if name != "prepare" || call.first_child().and_then(variable_name) != Some("wpdb") {
            continue;
        }
        let args: Vec<_> = call_args(call).collect();
        let Some(&query) = args.first() else { continue };
        if args.iter().any(|a| a.kind() == SPREAD_ARG) {
            continue;
        }
        let query = unparen(query);
        let pasted = matches!(query.kind(), INTERPOLATED_STRING)
            || query.kind() == BINARY_EXPR
                && query.descendants().any(|d| {
                    matches!(d.kind(), VARIABLE | PROPERTY_FETCH)
                        && !d.text().ends_with(b"prefix")
                        && !String::from_utf8_lossy(d.text()).contains("->")
                });
        let without = args.len() == 1 && string_value(query).is_some_and(|q| !q.contains('%'));
        if args.len() == 1 && (pasted || without) {
            found.push(call);
        }
    }
    for call in found {
        cx.report(call, "`prepare` has no values to put into the query")
            .note("write `%s`, `%d` or `%f` placeholders and pass the values after the query")
            .emit();
    }
}

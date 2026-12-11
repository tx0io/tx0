use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, call_args, calls, method_calls, string_value, unparen, variable_name};

rule! {
    /// `$db->query("SELECT * FROM t WHERE name = '$name'")`: a query that pastes values
    /// into its text depends on every one of them being escaped correctly, wherever it
    /// came from; bound parameters remove the question. Values that are cast to numbers
    /// or passed through an escaping function are left alone, and so are table names:
    /// constants, `prefix` and `table` properties and the properties of `$wpdb`.
    SqlBuiltByConcatenation,
    "sql-built-by-concatenation",
    Strict,
    Warning,
    ["security", "cwe-89"],
    "an SQL query is built by pasting values into its text",
}

/// Whether a value is escaped or numeric, so that pasting it is safe.
fn safe(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    match node.kind() {
        LITERAL | CAST_EXPR | NAME_EXPR | CLASS_CONST => true,
        CALL_EXPR => Call::of(node).is_some_and(|c| {
            let n = c.name();
            n.contains("escape")
                || n.contains("quote")
                || n.starts_with("int")
                || n.starts_with("abs")
                || n == "count"
                || n.starts_with("esc_")
                || n == "implode" && c.args().all(safe)
        }),
        METHOD_CALL => crate::syntax::method_name(node).is_some_and(|n| {
            n.contains("escape") || n.contains("quote") || n == "prefix" || n.contains("table")
        }),
        PROPERTY_FETCH => {
            node.text().ends_with(b"prefix")
                || node.child_tokens().last().is_some_and(|t| {
                    let name = t.text().to_ascii_lowercase();
                    name.ends_with(b"prefix") || name.windows(5).any(|w| w == b"table")
                })
                || node.first_child().and_then(variable_name) == Some("wpdb")
        }
        _ => false,
    }
}

/// The first pasted value in a query text that is not known to be safe.
fn pasted(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let node = unparen(node);
    match node.kind() {
        BINARY_EXPR if node.child_tokens().next().is_some_and(|t| t.kind() == DOT) => {
            node.children().find_map(|c| {
                if matches!(unparen(c).kind(), BINARY_EXPR | INTERPOLATED_STRING) {
                    pasted(c)
                } else if safe(c) {
                    None
                } else {
                    Some(c)
                }
            })
        }
        INTERPOLATED_STRING | HEREDOC => node
            .children()
            .filter(|p| p.kind() == INTERPOLATION || p.kind() != STRING_FRAGMENT)
            .find_map(|p| {
                let value = if p.kind() == INTERPOLATION { p.first_child()? } else { p };
                (!safe(value)).then_some(value)
            }),
        _ => None,
    }
}

/// Whether a text starts like SQL.
fn sql_like(node: SyntaxNode<'_>) -> bool {
    let mut first = unparen(node);
    while first.kind() == BINARY_EXPR {
        let Some(left) = first.first_child() else { return false };
        first = left;
    }
    let text = string_value(first)
        .unwrap_or_else(|| String::from_utf8_lossy(first.text()).trim_start_matches(['"', '\'']).to_owned());
    let upper = text.trim_start().to_ascii_uppercase();
    ["SELECT ", "INSERT ", "UPDATE ", "DELETE ", "REPLACE ", "ALTER ", "DROP ", "CREATE "]
        .iter()
        .any(|k| upper.starts_with(k))
}

fn check(cx: &mut Context<'_>) {
    let mut queries: Vec<(SyntaxNode<'_>, SyntaxNode<'_>)> = Vec::new();
    for call in calls(cx) {
        let arg = match call.name() {
            "mysqli_query" | "mysqli_real_query" | "pg_query" | "sqlsrv_query" => {
                call.arg(call.arg_count().saturating_sub(1))
            }
            _ => None,
        };
        queries.extend(arg.map(|a| (call.node, a)));
    }
    for (call, name) in method_calls(cx) {
        if matches!(
            name.as_str(),
            "query"
                | "exec"
                | "get_results"
                | "get_row"
                | "get_var"
                | "get_col"
                | "prepare"
                | "statement"
                | "unprepared"
        ) {
            queries.extend(call_args(call).next().map(|a| (call, a)));
        }
    }
    let mut found = Vec::new();
    for (call, query) in queries {
        if !sql_like(query) {
            continue;
        }
        if let Some(value) = pasted(query) {
            found.push((value, call));
        }
    }
    for (value, call) in found {
        cx.report(value, "this value is pasted into the SQL text")
            .label(call, "the query runs here")
            .note("pass values as bound parameters")
            .emit();
    }
}

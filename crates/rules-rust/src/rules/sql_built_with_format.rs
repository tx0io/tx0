use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, MACRO_CALL, METHOD_CALL_EXPR, REF_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall, macro_args, macro_name, string_literal, text, unparen};

declare! {
    /// `conn.execute(&format!("DELETE FROM users WHERE name = '{name}'"))` puts a value into
    /// the text of a query, where a quote in it ends the string and the rest runs as SQL
    /// (CWE-89). Every database crate takes parameters, as `$1` or `?`, that keep values
    /// out of the query text.
    SqlBuiltWithFormat, "sql-built-with-format", Recommended, Warning, ["security", "cwe-89"],
    "a SQL query is built with `format!` from values"
}

const QUERY_METHODS: [&str; 9] = [
    "query",
    "query_as",
    "query_scalar",
    "execute",
    "prepare",
    "batch_execute",
    "query_row",
    "query_one",
    "query_opt",
];
const KEYWORDS: [&str; 8] =
    ["select ", "insert ", "update ", "delete ", "with ", "create ", "drop ", "alter "];

/// Whether an argument is `format!(...)` or `&format!(...)` whose template is SQL with a
/// placeholder.
fn formatted_sql(arg: SyntaxNode<'_>) -> bool {
    let mut arg = unparen(arg);
    if arg.kind() == REF_EXPR {
        let Some(inner) = arg.first_child() else { return false };
        arg = inner;
    }
    if arg.kind() != MACRO_CALL || macro_name(arg) != Some("format") {
        return false;
    }
    let Some(args) = macro_args(arg) else { return false };
    let Some(template) = args.first().and_then(|t| string_literal(*t)) else { return false };
    let lower = template.trim_start().to_ascii_lowercase();
    KEYWORDS.iter().any(|k| lower.starts_with(k)) && template.contains('{')
}

impl SqlBuiltWithFormat {
    fn run(cx: &mut Context<'_>) {
        let mut candidates: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if QUERY_METHODS.contains(&text(c.name))
                && let Some(arg) = c.arguments().next()
            {
                candidates.push((arg, text(c.name).to_owned()));
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let last = path.rsplit("::").next().unwrap_or("");
            if QUERY_METHODS.contains(&last)
                && let Some(arg) = c.arguments().next()
            {
                candidates.push((arg, last.to_owned()));
            }
        }
        for (arg, method) in candidates {
            if formatted_sql(arg) {
                cx.report(arg, format!("the query passed to `{method}` is built with `format!`"))
                    .note("pass values as query parameters")
                    .emit();
            }
        }
    }
}

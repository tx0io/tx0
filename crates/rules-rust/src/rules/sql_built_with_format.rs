use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, LET_STMT, MACRO_CALL, METHOD_CALL_EXPR, PATH_EXPR, REF_EXPR};
use tx0_syntax::SyntaxNode;

use crate::scope::{BindingKind, Scopes};
use crate::syntax::{Call, MethodCall, macro_args, macro_name, string_literal, text, unparen};

declare! {
    /// `conn.execute(&format!("DELETE FROM users WHERE name = '{name}'"))` puts a value into
    /// the text of a query, where a quote in it ends the string and the rest runs as SQL
    /// (CWE-89). Every database crate takes parameters, as `$1` or `?`, that keep values
    /// out of the query text.
    ///
    /// Not every placeholder is a value. A table or column name after `FROM`, `JOIN`,
    /// `INTO`, `UPDATE` or `TABLE` cannot be passed as a parameter, and a list of
    /// parameter marks such as `IN ({marks})`, built from `?` for each value, is how values
    /// are passed. A query whose every placeholder is one of these is left alone.
    SqlBuiltWithFormat, "sql-built-with-format", Recommended, Warning, ["security", "cwe-89"],
    "a SQL query is built with `format!` from values"
}

const QUERY_METHODS: [&str; 10] = [
    "query",
    "sql_query",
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
    if !KEYWORDS.iter().any(|k| lower.starts_with(k)) {
        return false;
    }
    let positional: Vec<String> =
        args.iter().skip(1).map(|a| String::from_utf8_lossy(a.text()).into_owned()).collect();
    let mut next = 0;
    let mut any = false;
    let mut values = false;
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' if bytes.get(i + 1) == Some(&b'{') => i += 2,
            b'{' => {
                let Some(close) = template[i..].find('}').map(|c| i + c) else { break };
                let inner = &template[i + 1..close];
                let name = inner.split(':').next().unwrap_or("").trim();
                let name = if name.is_empty() {
                    next += 1;
                    positional.get(next - 1).cloned().unwrap_or_default()
                } else if let Ok(at) = name.parse::<usize>() {
                    positional.get(at).cloned().unwrap_or_default()
                } else {
                    name.to_owned()
                };
                any = true;
                let list = template[..i].trim_end().ends_with('(');
                if !(identifier_position(&template[..i]) || (list && parameter_marks(&name))) {
                    values = true;
                }
                i = close + 1;
            }
            _ => i += 1,
        }
    }
    any && values
}

/// Whether a placeholder that follows `before` stands for a table or column name: the
/// last word before it is `FROM`, `JOIN`, `INTO`, `UPDATE` or `TABLE`, or it continues a
/// quoted name.
fn identifier_position(before: &str) -> bool {
    let lower = before.to_ascii_lowercase();
    let trimmed = lower.trim_end_matches(['"', '`', '[']);
    let quoted = trimmed.len() != lower.len();
    let last = trimmed.split_whitespace().last().unwrap_or("");
    let word = trimmed.ends_with(char::is_whitespace) || quoted;
    word && matches!(last, "from" | "join" | "into" | "update" | "table" | "exists")
}

/// Whether a placeholder's name says that it holds parameter marks, as `marks` or
/// `placeholders` built from `?` or `$n` for each value. Only a placeholder that opens a
/// parenthesized list counts.
fn parameter_marks(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["placeholder", "marks", "qmarks", "binds", "bind_list", "params_sql"].iter().any(|w| lower.contains(w))
}

/// Whether an argument is a local, as in `&sql` or `sql.as_str()`, bound once by
/// `let sql = format!(...)` to SQL with a value placeholder.
fn formatted_local(cx: &Context<'_>, scopes: &Scopes, arg: SyntaxNode<'_>) -> bool {
    let mut arg = unparen(arg);
    if arg.kind() == REF_EXPR {
        let Some(inner) = arg.first_child() else { return false };
        arg = unparen(inner);
    }
    if let Some(call) = MethodCall::of(arg)
        && matches!(text(call.name), "as_str" | "as_ref" | "clone")
        && call.arguments().next().is_none()
    {
        arg = unparen(call.receiver);
    }
    if arg.kind() != PATH_EXPR {
        return false;
    }
    let Some(binding) = scopes.binding_of(arg) else { return false };
    if binding.kind != BindingKind::Let || binding.mutable {
        return false;
    }
    cx.tree()
        .node(binding.decl)
        .ancestors()
        .find(|a| a.kind() == LET_STMT)
        .is_some_and(|stmt| stmt.children().any(formatted_sql))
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
        if candidates.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for (arg, method) in candidates {
            if formatted_sql(arg) || formatted_local(cx, &scopes, arg) {
                cx.report(arg, format!("the query passed to `{method}` is built with `format!`"))
                    .note("pass values as query parameters")
                    .emit();
            }
        }
    }
}

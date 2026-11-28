use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `db.rawQuery("SELECT * FROM users WHERE name = '$name'", null)` lets a value with a quote
/// change the query, so a crafted name reads or deletes other data. Placeholders with bound
/// arguments keep values out of the SQL.
///
/// Reported for `rawQuery`, `execSQL`, `executeQuery`, `executeUpdate`, `execute`,
/// `prepareStatement`, `createQuery` and `createNativeQuery` when the query is a string with
/// templates, or built with `+`, and starts like SQL.
pub(crate) struct QueryFromStrings(RuleInfo);

impl QueryFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "an SQL query is built from strings with values in them",
        ))
    }
}

impl Default for QueryFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QueryFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !SQL_CALLS.contains(&name) || call.receiver().is_none() {
                continue;
            }
            let Some(query) = call.args().first().copied() else { continue };
            if !built_from_parts(query) || !looks_like_sql(query) {
                continue;
            }
            cx.report(
                query,
                format!("the query passed to `{name}` is built from strings with values in them"),
            )
            .note("use placeholders and bind the values")
            .emit();
        }
    }
}

const SQL_CALLS: &[&str] = &[
    "rawQuery",
    "execSQL",
    "executeQuery",
    "executeUpdate",
    "execute",
    "prepareStatement",
    "createQuery",
    "createNativeQuery",
];

/// Whether the literal text at the start of a query starts with an SQL keyword.
fn looks_like_sql(query: SyntaxNode<'_>) -> bool {
    let first = unparen(query).descendants().find(|n| n.kind() == STRING_TEMPLATE);
    let Some(first) = first.or(Some(unparen(query))).filter(|n| n.kind() == STRING_TEMPLATE) else {
        return false;
    };
    let literal: String = first
        .tokens()
        .filter(|t| matches!(t.kind(), STRING_LITERAL | STRING_CONTENT))
        .map(|t| token_text(t).trim_start_matches('"').to_owned())
        .collect();
    let word = literal
        .trim_start()
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    matches!(
        word.as_str(),
        "SELECT"
            | "INSERT"
            | "UPDATE"
            | "DELETE"
            | "DROP"
            | "CREATE"
            | "ALTER"
            | "REPLACE"
            | "MERGE"
            | "WITH"
    )
}

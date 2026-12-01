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
/// `prepareStatement`, `createQuery`, `createNativeQuery`, `query` (Room's
/// `SupportSQLiteDatabase` and `RoomDatabase`) and Room's `SimpleSQLiteQuery` when the query
/// is a string with templates, or built with `+`, and starts like SQL. For the calls of Room,
/// whose queries often put table and column names together, a part must sit where SQL
/// takes a value, after `=`, `LIKE` or `IN (` or in quotes.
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
            let room_query = name == "SimpleSQLiteQuery" && call.receiver().is_none();
            if !room_query && (!SQL_CALLS.contains(&name) || call.receiver().is_none()) {
                continue;
            }
            let Some(query) = call.args().first().copied() else { continue };
            if !built_from_parts(query) || !looks_like_sql(query) {
                continue;
            }
            // Room's queries are often built with table and column names; only a value
            // written into the place of a value counts there.
            if (room_query || name == "query") && !value_inserted(text(query)) {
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
    "query",
];

/// Whether a query written as a template or a concatenation inserts something where SQL
/// takes a value: after `=`, `<`, `>`, `LIKE` or `IN (`, or inside quotes.
fn value_inserted(query: &str) -> bool {
    let bytes = query.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &query[at..];
        let Some(i) = rest.find(['$', '"']) else { break };
        let pos = at + i;
        let inserted = if bytes[pos] == b'$' {
            let expression: &str = if bytes.get(pos + 1) == Some(&b'{') {
                query[pos + 2..].split('}').next().unwrap_or("")
            } else {
                let rest = &query[pos + 1..];
                &rest[..rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len())]
            };
            !expression.is_empty() && !constant_name(expression)
        } else {
            // The end of a literal followed by `+`: `"... = '" + name`.
            query[pos + 1..].trim_start().starts_with('+')
        };
        if inserted {
            let before = query[..pos].trim_end().to_ascii_uppercase();
            if before.ends_with(['=', '<', '>', '\'', '%'])
                || before.ends_with("LIKE")
                || before.ends_with("IN (")
                || before.ends_with("IN(")
            {
                return true;
            }
        }
        at = pos + 1;
    }
    false
}

/// Whether an inserted expression names a constant: its last name is in upper case, as
/// `TABLE_NAME` or `MessageTable.TABLE_NAME`.
fn constant_name(expression: &str) -> bool {
    let expression = expression.trim();
    expression.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        && expression.rsplit('.').next().is_some_and(|last| {
            last.chars().any(|c| c.is_ascii_uppercase())
                && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
}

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

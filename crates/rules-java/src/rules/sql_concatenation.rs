use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{built_string, calls_named, concat_operands, initializer, string_value};
use crate::scope::{Scopes, VarKind};
use crate::syntax::{Call, unparen};

/// `statement.executeQuery("SELECT * FROM users WHERE name = '" + name + "'")` puts a value
/// into the text of a query, so a value with a quote in it changes the query. Parameters of
/// a `PreparedStatement`, bound with `setString` and the like, keep values apart from the
/// SQL.
///
/// Reported are the methods of JDBC and JPA that take SQL or JPQL text (`execute`,
/// `executeQuery`, `executeUpdate`, `addBatch`, `prepareStatement`, `prepareCall`,
/// `createQuery`, `createNativeQuery`) when their first argument, or the local variable it
/// names, is a string built at run time from a literal that starts like SQL and a value
/// that is not a constant.
pub(crate) struct SqlConcatenation(RuleInfo);

impl SqlConcatenation {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-concatenation",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "SQL text is built from strings and values and then run",
        ))
    }
}

impl Default for SqlConcatenation {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: [&str; 10] = [
    "execute",
    "executeQuery",
    "executeUpdate",
    "executeLargeUpdate",
    "addBatch",
    "prepareStatement",
    "prepareCall",
    "createQuery",
    "createNativeQuery",
    "createSQLQuery",
];

const KEYWORDS: [&str; 12] = [
    "select", "insert", "update", "delete", "merge", "create", "drop", "alter", "truncate", "with", "call",
    "grant",
];

impl Rule for SqlConcatenation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &METHODS) {
            if call.receiver.is_none() {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            let text = if built_string(arg) {
                Some(arg)
            } else {
                scopes
                    .variable_of(arg)
                    .filter(|v| v.kind == VarKind::Local && scopes.references(*v).count() == 1)
                    .and_then(|v| initializer(v.node))
                    .map(unparen)
                    .filter(|init| built_string(*init))
            };
            if let Some(text) = text.filter(|t| starts_like_sql(*t)) {
                found.push((node, call, text));
            }
        }
        for (node, call, text) in found {
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(node, format!("`{name}` runs SQL built from strings and values"))
                .label(text, "the SQL text is built here")
                .note("a `PreparedStatement` with `?` parameters keeps values out of the SQL")
                .emit();
        }
    }
}

/// Whether the first literal of a built string starts with an SQL keyword.
fn starts_like_sql(expr: SyntaxNode<'_>) -> bool {
    let first = match Call::of(expr) {
        Some(call) if call.named("format") => call.arguments().next(),
        Some(call) => call.receiver,
        None => concat_operands(expr).into_iter().next(),
    };
    let Some(text) = first.and_then(string_value) else { return false };
    let word: String = text.trim_start().chars().take_while(char::is_ascii_alphabetic).collect();
    KEYWORDS.contains(&word.to_ascii_lowercase().as_str())
}

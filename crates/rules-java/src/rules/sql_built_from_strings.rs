use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::strings::built_at_run_time;
use crate::syntax::calls_named;

/// `statement.executeQuery("SELECT * FROM users WHERE name = '" + name + "'")` builds a
/// query from strings at run time. A value with a quote in it ends the literal and adds SQL
/// of its own (CWE-89). A `PreparedStatement` with `?` placeholders, or named parameters
/// of the persistence API, passes values apart from the query text.
///
/// Reported are the query arguments of `executeQuery`, `executeUpdate`, `executeLargeUpdate`,
/// `execute`, `addBatch`, `prepareStatement`, `prepareCall`, `createQuery`,
/// `createNativeQuery` and `nativeSQL` that are a concatenation with a part that is not a
/// constant, or a `String.format`.
pub(crate) struct SqlBuiltFromStrings(RuleInfo);

impl SqlBuiltFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "a database query is built by joining strings at run time",
        ))
    }
}

impl Default for SqlBuiltFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

const QUERY_METHODS: [&str; 10] = [
    "executeQuery",
    "executeUpdate",
    "executeLargeUpdate",
    "execute",
    "addBatch",
    "prepareStatement",
    "prepareCall",
    "createQuery",
    "createNativeQuery",
    "nativeSQL",
];

impl Rule for SqlBuiltFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (_, call) in calls_named(
            cx,
            &[
                "executeQuery",
                "executeUpdate",
                "executeLargeUpdate",
                "execute",
                "addBatch",
                "prepareStatement",
                "prepareCall",
                "createQuery",
                "createNativeQuery",
                "nativeSQL",
            ],
        ) {
            if call.receiver.is_none() || !QUERY_METHODS.iter().any(|m| call.named(m)) {
                continue;
            }
            let Some(query) = call.arguments().next() else { continue };
            let source = scopes.variable_of(query).map_or(query, |v| v.node);
            if !built_at_run_time(&scopes, query) || !looks_like_sql(cx.text_of(source)) {
                continue;
            }
            cx.report(query, "the query is put together from strings at run time")
                .note("pass values as parameters of a prepared statement instead")
                .emit();
        }
    }
}

/// Whether the text of an expression contains an SQL keyword, so that `execute` of other
/// APIs is left alone.
fn looks_like_sql(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    ["SELECT ", "INSERT ", "UPDATE ", "DELETE ", " WHERE ", " FROM ", "DROP ", "CREATE ", "ALTER ", " SET "]
        .iter()
        .any(|k| upper.contains(k))
}

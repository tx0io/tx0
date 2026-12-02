use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ATTRIBUTE_EXPR, BINARY_EXPR, CALL_EXPR, FSTRING, PERCENT, PLUS, REPLACEMENT_FIELD, STRING, STRING_LIT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, callee, callee_last, is_constant_string};
use crate::fixed::{Sink, is_fixed};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `cursor.execute(f"SELECT * FROM users WHERE name = '{name}'")`: a query built by
/// formatting values into its text breaks on quotes in the values, and lets whoever
/// controls them change the query (CWE-89). Database drivers take the values apart from
/// the query, as in `cursor.execute("... WHERE name = %s", (name,))`.
///
/// Reported are calls of methods named `execute`, `executemany`, `executescript`, `raw`
/// and `extra`, and of `text` from `sqlalchemy` (also as `sqlmodel.text`), as in
/// `session.execute(text(f"... '{name}'"))`, where an f-string must put a value, not only
/// names of tables or columns, into the query, whose first argument starts with an SQL keyword and is an f-string with
/// replacement fields, a `%` format or a `.format` call with values, or a concatenation
/// with something that is not a literal. Queries whose values are all fixed when the code
/// is written are left alone: literals, numbers, identifiers quoted by the database layer
/// (`quote_name`) and lists of placeholders such as `", ".join(["%s"] * n)`.
pub(crate) struct SqlBuiltFromStrings(RuleInfo);

impl SqlBuiltFromStrings {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "sql-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "an SQL query is built by formatting values into its text",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for SqlBuiltFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: &[&[u8]] = &[b"execute", b"executemany", b"executescript", b"raw", b"extra"];

/// The functions that turn the text of a statement into something to run.
pub(super) const TEXT_CONSTRUCTORS: &[&str] =
    &["sqlalchemy.text", "sqlalchemy.sql.text", "sqlalchemy.sql.expression.text", "sqlmodel.text"];
const KEYWORDS: &[&str] = &["select ", "insert ", "update ", "delete ", "replace ", "with ", "merge "];

impl Rule for SqlBuiltFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(last) = callee_last(call) else { continue };
            let method =
                METHODS.contains(&last) && call.first_child().is_some_and(|c| c.kind() == ATTRIBUTE_EXPR);
            if !method && !last.ends_with(b"text") {
                continue;
            }
            let Some(query) = Args::of(call).and_then(|a| a.positional.first().copied()) else { continue };
            let query = unparen(query);
            let Some(how) = formatted(query) else { continue };
            if !starts_with_sql(query) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !method {
                if !callee(scopes, call).is_some_and(|q| TEXT_CONSTRUCTORS.contains(&q.as_str())) {
                    continue;
                }
                // Names of tables and columns cannot be parameters; see `sql-formatted-before-execution`.
                if query.kind() == STRING_LIT && !super::sql_formatted_before_execution::formats_value(query)
                {
                    continue;
                }
            }
            if is_fixed(scopes, query, Sink::Sql) {
                continue;
            }
            cx.report(query, format!("this query is built with {how}"))
                .note("pass the values to the driver apart from the query, as parameters")
                .emit();
        }
    }
}

/// How a query is built from values, if it is.
pub(super) fn formatted(query: SyntaxNode<'_>) -> Option<&'static str> {
    match query.kind() {
        k if k == STRING_LIT => query
            .children()
            .any(|f| f.kind() == FSTRING && f.children().any(|r| r.kind() == REPLACEMENT_FIELD))
            .then_some("an f-string"),
        k if k == BINARY_EXPR => {
            let mut parts = query.children();
            let (left, right) = (unparen(parts.next()?), unparen(parts.next()?));
            if query.child_token(PERCENT).is_some() {
                return (left.kind() == STRING_LIT && !is_constant_string(right)).then_some("`%` formatting");
            }
            if query.child_token(PLUS).is_some() {
                let literal = |n: SyntaxNode<'_>| {
                    is_constant_string(n) || (n.kind() == BINARY_EXPR && formatted(n).is_none())
                };
                return (!(literal(left) && literal(right))).then_some("concatenation");
            }
            None
        }
        k if k == CALL_EXPR => {
            let callee = query.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR)?;
            let string = callee.first_child().map(unparen).filter(|s| s.kind() == STRING_LIT)?;
            let args = Args::of(query)?;
            let has_values = args.unpacked || !args.positional.is_empty() || !args.keywords.is_empty();
            (callee_last(query) == Some(b"format") && has_values && string.kind() == STRING_LIT)
                .then_some("`str.format`")
        }
        _ => None,
    }
}

/// Whether the first string part of a query starts with an SQL keyword.
pub(super) fn starts_with_sql(query: SyntaxNode<'_>) -> bool {
    let first = query.descendants().find(|n| n.kind() == STRING_LIT);
    let Some(first) = first.or_else(|| (query.kind() == STRING_LIT).then_some(query)) else { return false };
    let mut text = String::new();
    for token in first.tokens() {
        if token.kind() == STRING
            || token.kind() == tx0_python::kind::FSTRING_MIDDLE
            || token.kind() == tx0_python::kind::FSTRING_START
        {
            text.push_str(&String::from_utf8_lossy(token.text()));
        }
        if text.len() > 40 {
            break;
        }
    }
    let body = text.trim_start_matches(|c: char| c.is_ascii_alphabetic() && "rRbBuUfF".contains(c));
    let body = body.trim_start_matches(['"', '\'']).trim_start().to_ascii_lowercase();
    KEYWORDS.iter().any(|k| body.starts_with(k))
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ATTRIBUTE_EXPR, CALL_EXPR, FLOAT, FSTRING, FSTRING_MIDDLE, IDENT, INT, LITERAL, NAME, REPLACEMENT_FIELD,
    STRING, STRING_LIT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use super::sql_built_from_strings::{TEXT_CONSTRUCTORS, formatted, starts_with_sql};
use crate::api::{Args, callee, callee_last, sole_value};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `query = f"SELECT * FROM users WHERE name = '{name}'"` and then `cursor.execute(query)`:
/// the query is built by formatting values into its text, which breaks on quotes in the
/// values and lets whoever controls them change the query (CWE-89), only the formatting
/// happens a line earlier than the call that runs it. The same holds for `SQLAlchemy`'s
/// `text(...)`, Django's `RawSQL(...)` and pandas' `read_sql`, which run the text they are
/// given as it is.
///
/// Reported are the first arguments of `execute`, `executemany`, `executescript`, `raw`
/// and `extra` that are a variable bound once to such a string, and the query given to
/// `sqlalchemy.text` through such a variable, or to `django.db.models.RawSQL`,
/// `pandas.read_sql` or `pandas.read_sql_query`, directly or through such a variable
/// (`sql-built-from-strings` reports a formatted string given to `text` directly). The string must start
/// with an SQL keyword and be an f-string with replacement fields, a `%` format or
/// `.format` call with values, or a concatenation with something that is not a literal.
/// Parameters (`:name` with `text`, `params=` with `read_sql`) keep the values apart from
/// the query.
///
/// Parameters cannot stand for the names of tables and columns, so an f-string whose
/// fields all sit where a name goes (after `FROM`, `INTO`, `UPDATE`, `JOIN` or `TABLE`,
/// after a `.` or inside identifier quotes), or hold a constant in capitals or a number
/// made with `int(...)`, is left alone, and so is a query whose values are all fixed when the
/// code is written, as `sql-built-from-strings` reads them, and so are test files and schema migrations
/// (files in a `migrations` or `alembic` directory), which run with values fixed in the
/// code. Code that formats names and values from inside the program still makes findings,
/// which is why the rule is strict.
pub(crate) struct SqlFormattedBeforeExecution(RuleInfo);

impl SqlFormattedBeforeExecution {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "sql-formatted-before-execution",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-89"],
            "a query formatted from values reaches the database through a variable or a raw query wrapper",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for SqlFormattedBeforeExecution {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: &[&[u8]] = &[b"execute", b"executemany", b"executescript", b"raw", b"extra"];
const RUNNERS: &[&str] = &[
    "sqlalchemy.text",
    "sqlalchemy.sql.text",
    "sqlalchemy.sql.expression.text",
    "sqlmodel.text",
    "pandas.read_sql",
    "pandas.read_sql_query",
    "django.db.models.RawSQL",
    "django.db.models.expressions.RawSQL",
];

impl Rule for SqlFormattedBeforeExecution {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || in_migration(cx.path()) {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(last) = callee_last(call) else { continue };
            let method =
                METHODS.contains(&last) && call.first_child().is_some_and(|c| c.kind() == ATTRIBUTE_EXPR);
            let runner = matches!(last, b"text" | b"read_sql" | b"read_sql_query" | b"RawSQL");
            if !method && !runner {
                continue;
            }
            let Some(query) = Args::of(call).and_then(|a| a.positional.first().copied()).map(unparen) else {
                continue;
            };
            // A direct formatted argument of the methods is the other rule's.
            if method && query.kind() != NAME {
                continue;
            }
            if query.kind() != NAME && formatted(query).is_none() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(runner) = (if method { Some(String::new()) } else { callee(scopes, call) }) else {
                continue;
            };
            if !method && !RUNNERS.contains(&runner.as_str()) {
                continue;
            }
            // So is a direct formatted argument of SQLAlchemy's `text`.
            if TEXT_CONSTRUCTORS.contains(&runner.as_str()) && query.kind() != NAME {
                continue;
            }
            let built =
                if query.kind() == NAME { sole_value(scopes, query).map(unparen) } else { Some(query) };
            let Some(built) = built else { continue };
            let Some(how) = formatted(built) else { continue };
            if !starts_with_sql(built) || (built.kind() == STRING_LIT && !formats_value(built)) {
                continue;
            }
            if crate::fixed::is_fixed(scopes, built, crate::fixed::Sink::Sql) {
                continue;
            }
            found.push((query, how, query.kind() == NAME));
        }
        for (query, how, through_variable) in found {
            let message = if through_variable {
                format!("this query was built with {how} before it is run")
            } else {
                format!("this query is built with {how}")
            };
            report(cx, query, message);
        }
    }
}

/// Whether a path is that of a schema migration script.
fn in_migration(path: &str) -> bool {
    path.split(['/', '\\']).any(|part| part == "migrations" || part == "alembic")
}

/// Whether an f-string puts at least one value into the query, rather than only names of
/// tables or columns, constants and numbers.
pub(super) fn formats_value(string: SyntaxNode<'_>) -> bool {
    let mut before = String::new();
    for part in string.elements() {
        match part {
            Element::Token(t) if t.kind() == STRING => {
                before = String::from_utf8_lossy(t.text()).into_owned();
            }
            Element::Node(f) if f.kind() == FSTRING => {
                for piece in f.elements() {
                    match piece {
                        Element::Token(t) if t.kind() == FSTRING_MIDDLE => {
                            before = String::from_utf8_lossy(t.text()).into_owned();
                        }
                        Element::Node(field) if field.kind() == REPLACEMENT_FIELD => {
                            if !(name_position(&before) || field.first_child().is_some_and(fixed_value)) {
                                return true;
                            }
                            before.clear();
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether the query text right before a field ends where a table or column name goes.
fn name_position(before: &str) -> bool {
    let text = before.trim_end().to_ascii_lowercase();
    if text.ends_with(['.', '"', '`', '[']) {
        return true;
    }
    let last = text.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("");
    let spaced = before.len() > before.trim_end().len();
    spaced && ["from", "into", "update", "join", "table", "exists"].contains(&last)
}

/// Whether a field holds a constant named in capitals, a number, or a number made with
/// `int(...)`, none of which can change the query's structure.
fn fixed_value(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == LITERAL => expr.first_token().is_some_and(|t| [INT, FLOAT].contains(&t.kind())),
        k if k == NAME || k == ATTRIBUTE_EXPR => {
            let ident = if k == NAME { expr.first_token() } else { expr.child_token(IDENT) };
            ident.is_some_and(|t| {
                let text = t.text();
                text.iter().any(u8::is_ascii_uppercase) && !text.iter().any(u8::is_ascii_lowercase)
            })
        }
        k if k == CALL_EXPR => expr
            .first_child()
            .is_some_and(|c| c.kind() == NAME && matches!(c.text(), b"int" | b"float" | b"len")),
        _ => false,
    }
}

fn report(cx: &mut Context<'_>, query: SyntaxNode<'_>, message: String) {
    cx.report(query, message)
        .note("pass the values to the driver apart from the query, as parameters")
        .emit();
}

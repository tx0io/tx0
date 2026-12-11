use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, CALL_EXPR, NAME, PLUS};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::sql::{Handles, PACKAGE, sqlx_statement};
use crate::syntax::{arguments, called, method_call, operator, unparen};

/// `db.Query("SELECT * FROM users WHERE name = '" + name + "'")`: a value spliced into the
/// text of a statement is parsed as SQL, so a quote in it ends the literal and the rest
/// runs as part of the statement. Placeholders, as in `db.Query("... WHERE name = ?",
/// name)`, send the value apart from the statement.
///
/// The method must be `Query`, `QueryRow`, `Exec`, `Prepare` or their `Context` forms, or
/// one of sqlx such as `Select`, `Get`, `Queryx`, `MustExec` or `NamedExec`, in a file that
/// imports `database/sql` or sqlx, or called on a field or variable that another file of
/// the package declares with a handle type of either, as `d.db` for a field `db *sql.DB` or
/// `a.db` for a field `db *sqlx.DB`.
/// The statement argument a concatenation with a
/// part that is not constant, or a call of `fmt.Sprintf` with arguments, whose constant
/// text starts with an SQL keyword such as `SELECT`, `INSERT`, `UPDATE`, `DELETE` or
/// `WITH`. The statement may also be a local variable declared with such a value, as in
/// `q := fmt.Sprintf("SELECT ... %s", name)` followed by `db.Query(q)`. Names of tables or
/// columns cannot be placeholders; when they come from a fixed set in the program, the
/// finding can be suppressed.
pub(crate) struct SqlBuiltFromStrings(RuleInfo);

impl SqlBuiltFromStrings {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "sql-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "an SQL statement passed to a query method is pieced together from strings at run time",
        );
        info.version = 3;
        Self(info)
    }
}

impl Default for SqlBuiltFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SqlBuiltFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&[
            "Query",
            "QueryRow",
            "Exec",
            "Prepare",
            "QueryContext",
            "QueryRowContext",
            "ExecContext",
            "PrepareContext",
            "Select",
            "Get",
            "Queryx",
            "QueryRowx",
            "MustExec",
            "NamedExec",
            "NamedQuery",
            "SelectContext",
            "GetContext",
            "QueryxContext",
            "QueryRowxContext",
            "MustExecContext",
            "NamedExecContext",
            "NamedQueryContext",
        ])
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        let handles = Handles::of(cx);
        if !handles.any() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            let at = match method {
                b"Query" | b"QueryRow" | b"Exec" | b"Prepare" => 0,
                b"QueryContext" | b"QueryRowContext" | b"ExecContext" | b"PrepareContext" => 1,
                _ => match sqlx_statement(method) {
                    Some(at) => at,
                    None => continue,
                },
            };
            if called(&scopes, call).is_some() || !handles.receives(&scopes, receiver) {
                continue;
            }
            let Some(statement) = arguments(call).get(at).map(|s| unparen(*s)) else { continue };
            let Some(text) = built_text(&scopes, statement) else { continue };
            if !starts_with_keyword(&text) {
                continue;
            }
            cx.report(statement, "this SQL statement is built from strings at run time")
                .note("pass values through placeholders instead of splicing them into the statement")
                .emit();
        }
    }
}

/// The constant text at the start of a statement that is built at run time: the first
/// part of a concatenation with a part that is not constant, or the format of a call of
/// `fmt.Sprintf` with arguments.
fn built_text(scopes: &Scopes<'_>, statement: SyntaxNode<'_>) -> Option<Vec<u8>> {
    if statement.kind() == NAME {
        let Target::Decl(Decl { kind: DeclKind::Var, value: Some(value), package_level: false, .. }) =
            scopes.resolve(statement)
        else {
            return None;
        };
        let value = unparen(value);
        return if value.kind() == NAME { None } else { built_text(scopes, value) };
    }
    if statement.kind() == BINARY_EXPR && operator(statement) == Some(PLUS) {
        if scopes.constant_string(statement).is_some() {
            return None;
        }
        let mut first = statement;
        while first.kind() == BINARY_EXPR && operator(first) == Some(PLUS) {
            first = unparen(first.first_child()?);
        }
        return scopes.constant_string(first);
    }
    if called(scopes, statement) == Some((b"fmt", b"Sprintf")) {
        let args = arguments(statement);
        return if args.len() > 1 { scopes.constant_string(args[0]) } else { None };
    }
    None
}

/// Keywords that start SQL statements.
const KEYWORDS: [&str; 9] =
    ["alter", "create", "delete", "drop", "insert", "replace", "select", "update", "with"];

fn starts_with_keyword(text: &[u8]) -> bool {
    let text = String::from_utf8_lossy(text);
    let word: String = text.trim_start().chars().take_while(char::is_ascii_alphabetic).collect();
    KEYWORDS.contains(&word.to_ascii_lowercase().as_str())
}

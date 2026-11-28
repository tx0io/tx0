use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG, ARG_LIST, ASSIGN_EXPR, BINARY_EXPR, IDENT, INTERPOLATED_STRING, INTERPOLATION, INVOCATION_EXPR,
    LITERAL, MEMBER_ACCESS, NAME_REF, OBJECT_CREATION,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, calls_named, is_string_literal, operation, unparen};
use crate::types::{type_child, type_text};

/// A command whose text is put together from strings, as in `new SqlCommand("... WHERE name =
/// '" + name + "'")`, runs whatever SQL the values contain once one of them comes from
/// outside. Parameters keep values out of the SQL. The places checked are the text argument of
/// `new SqlCommand`, `OleDbCommand`, `NpgsqlCommand` and the like, assignments to
/// `CommandText`, and EF Core's `FromSqlRaw` and `ExecuteSqlRaw`.
pub(crate) struct SqlFromStrings(RuleInfo);

impl SqlFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "SQL text is built by concatenating or interpolating values",
        ))
    }
}

impl Default for SqlFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SqlFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(name) = type_child(creation).map(type_text) else { continue };
            if !name.ends_with("Command")
                || !(name.contains("Sql")
                    || name.contains("OleDb")
                    || name.contains("Odbc")
                    || name.contains("Npgsql")
                    || name.contains("MySql"))
            {
                continue;
            }
            if let Some(first) = creation
                .child(ARG_LIST)
                .and_then(|a| a.children().find(|c| c.kind() == ARG))
                .and_then(tx0_syntax::SyntaxNode::first_child)
            {
                check(cx, first);
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let target = op.left.tokens().filter(|t| t.kind() == IDENT).last();
            if (op.operator == "=" || op.operator == "+=")
                && target.is_some_and(|t| t.text() == b"CommandText")
            {
                check(cx, op.right);
            }
        }
        for call in calls_named(cx, &["FromSqlRaw", "ExecuteSqlRaw", "ExecuteSqlRawAsync", "SqlQueryRaw"]) {
            if let Some(first) = call.arguments().next() {
                check(cx, first);
            }
        }
    }
}

fn check(cx: &mut Context<'_>, text: SyntaxNode<'_>) {
    if built(text) {
        cx.report(text, "SQL text is built from strings; values in it can change the statement")
            .note("pass values as parameters")
            .emit();
    }
}

/// Whether an expression concatenates a string literal with something that is not a
/// constant, or interpolates a value into a string.
fn built(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == INTERPOLATED_STRING {
        return expr
            .children()
            .any(|c| c.kind() == INTERPOLATION && c.first_child().is_some_and(|v| !constant(v)));
    }
    let Some(op) = operation(expr).filter(|o| o.operator == "+") else { return false };
    let literal = |e: SyntaxNode<'_>| {
        is_string_literal(unparen(e)) || operation(unparen(e)).is_some_and(|o| o.operator == "+")
    };
    (literal(op.left) || literal(op.right)) && (!constant(op.left) || !constant(op.right))
}

/// Whether an expression is made of literals and names written in capitals, which are
/// usually constants.
fn constant(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == LITERAL => true,
        k if k == NAME_REF || k == MEMBER_ACCESS => {
            let last = expr.tokens().filter(|t| t.kind() == IDENT).last();
            last.is_some_and(|t| {
                t.text().iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
            })
        }
        k if k == BINARY_EXPR => operation(expr).is_some_and(|o| constant(o.left) && constant(o.right)),
        k if k == INVOCATION_EXPR => Call::of(expr).is_some_and(|c| c.named("nameof")),
        _ => false,
    }
}

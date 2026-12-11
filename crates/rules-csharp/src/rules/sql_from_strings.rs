use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG, ARG_LIST, ASSIGN_EXPR, BINARY_EXPR, CONDITIONAL_EXPR, CONST_KW, FIELD_DECL, IDENT, INTERPOLATED_STRING,
    INTERPOLATION, INVOCATION_EXPR, LITERAL, LOCAL_DECL, MEMBER_ACCESS, NAME, NAME_REF, OBJECT_CREATION,
    VAR_DECLARATOR,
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
/// `CommandText`, EF Core's `FromSqlRaw`, `ExecuteSqlRaw` and `SqlQueryRaw`, and the SQL argument of
/// Dapper's `Query`, `Execute` and their kind, where its text starts with an SQL keyword and
/// puts a value where SQL takes one: after `=`, `LIKE` or `IN (`, or in quotes. Table and
/// column names put together are left alone there. The text may also be a local variable
/// assigned once, at its declaration.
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
        // Dapper's extension methods take the SQL first, or second when called on `SqlMapper`.
        // Their names are common, so the text must also read as SQL.
        for call in calls_named(cx, &DAPPER) {
            let Some(receiver) = call.receiver else { continue };
            let index = usize::from(receiver.text() == b"SqlMapper");
            let Some(sql) = call.arguments().nth(index) else { continue };
            // Dapper queries often put table names together; only a value written into the
            // place of a value counts there.
            if reads_as_sql(sql) && value_inserted(sql) {
                check(cx, sql);
            }
        }
    }
}

fn check(cx: &mut Context<'_>, text: SyntaxNode<'_>) {
    if built(text) || built_local(text).is_some_and(built) {
        cx.report(text, "SQL text is built from strings; values in it can change the statement")
            .note("pass values as parameters")
            .emit();
    }
}

/// The initializer of a local variable that a name refers to, when the variable is assigned
/// nowhere else: `var sql = $"...";` before `FromSqlRaw(sql)`.
fn built_local(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let expr = unparen(expr);
    if expr.kind() != NAME_REF || !crate::syntax::is_local(expr) {
        return None;
    }
    let name = expr.child_token(IDENT)?.text();
    let declared = crate::types::declaration(expr, name)?;
    let declarator = declared.parent().filter(|p| p.kind() == VAR_DECLARATOR)?;
    let scope = declarator.parent()?.parent()?;
    if crate::syntax::writes(scope, name) {
        return None;
    }
    declarator.children().filter(|c| c.kind() != NAME).last()
}

/// Whether an expression concatenates a string literal with something that is not a
/// constant, or interpolates a value into a string.
/// Dapper's methods that run SQL text.
const DAPPER: [&str; 19] = [
    "Query",
    "QueryAsync",
    "QueryFirst",
    "QueryFirstAsync",
    "QueryFirstOrDefault",
    "QueryFirstOrDefaultAsync",
    "QuerySingle",
    "QuerySingleAsync",
    "QuerySingleOrDefault",
    "QuerySingleOrDefaultAsync",
    "QueryMultiple",
    "QueryMultipleAsync",
    "QueryUnbufferedAsync",
    "Execute",
    "ExecuteAsync",
    "ExecuteScalar",
    "ExecuteScalarAsync",
    "ExecuteReader",
    "ExecuteReaderAsync",
];

/// Whether the first literal text of an interpolated string or a concatenation starts with
/// an SQL keyword.
fn reads_as_sql(expr: SyntaxNode<'_>) -> bool {
    let mut expr = unparen(expr);
    while let Some(op) = operation(expr).filter(|o| o.operator == "+") {
        expr = unparen(op.left);
    }
    let written = String::from_utf8_lossy(expr.text()).into_owned();
    let inner = written.trim_start_matches(['$', '@']).trim_start_matches('"');
    let word: String = inner.trim_start().chars().take_while(char::is_ascii_alphabetic).collect();
    matches!(
        word.to_ascii_uppercase().as_str(),
        "SELECT"
            | "INSERT"
            | "UPDATE"
            | "DELETE"
            | "MERGE"
            | "WITH"
            | "EXEC"
            | "EXECUTE"
            | "CALL"
            | "REPLACE"
            | "CREATE"
            | "DROP"
            | "ALTER"
            | "TRUNCATE"
    )
}

/// Whether a part of the text that is not a constant sits where SQL takes a value: after
/// `=`, `<`, `>`, `LIKE` or `IN (`, or inside quotes.
fn value_inserted(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let start = expr.text_range().start;
    let written = String::from_utf8_lossy(expr.text()).into_owned();
    let mut holes: Vec<SyntaxNode<'_>> = Vec::new();
    if expr.kind() == INTERPOLATED_STRING {
        holes.extend(
            expr.children()
                .filter(|c| c.kind() == INTERPOLATION)
                .filter(|c| c.first_child().is_some_and(|v| !constant(v))),
        );
    } else {
        let mut stack = vec![expr];
        while let Some(e) = stack.pop() {
            match operation(e).filter(|o| o.operator == "+") {
                Some(op) => {
                    stack.push(unparen(op.left));
                    stack.push(unparen(op.right));
                }
                None if !is_string_literal(e) && !constant(e) => holes.push(e),
                None => {}
            }
        }
    }
    holes.iter().any(|hole| {
        let at = (hole.text_range().start - start) as usize;
        let before = written.get(..at).unwrap_or("").trim_end().trim_end_matches('+').trim_end();
        let before = before.trim_end_matches('"').to_ascii_uppercase();
        before.ends_with(['=', '<', '>', '\'', '%'])
            || before.ends_with("LIKE")
            || before.ends_with("IN (")
            || before.ends_with("IN(")
    })
}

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
/// usually constants, or of `const` fields and locals, locals assigned once from such an
/// expression, conditionals between such expressions, and `list.Contains(x) ? x : "Name"`,
/// which picks a value of an allow-list.
fn constant(expr: SyntaxNode<'_>) -> bool {
    constant_at(expr, 0)
}

fn constant_at(expr: SyntaxNode<'_>, depth: u32) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == LITERAL => true,
        k if k == NAME_REF || k == MEMBER_ACCESS => {
            let last = expr.tokens().filter(|t| t.kind() == IDENT).last();
            last.is_some_and(|t| {
                t.text().iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
            }) || declared_const(expr)
                || (depth < 3 && built_local(expr).is_some_and(|init| constant_at(init, depth + 1)))
        }
        k if k == BINARY_EXPR => {
            operation(expr).is_some_and(|o| constant_at(o.left, depth) && constant_at(o.right, depth))
        }
        k if k == INVOCATION_EXPR => Call::of(expr).is_some_and(|c| c.named("nameof")),
        k if k == CONDITIONAL_EXPR => {
            let parts: Vec<_> = expr.children().collect();
            let [condition, yes, no] = parts.as_slice() else { return false };
            allow_listed(*condition, *yes, *no)
                || (constant_at(*yes, depth) && constant_at(*no, depth))
        }
        k if k == INTERPOLATED_STRING => expr
            .children()
            .filter(|c| c.kind() == INTERPOLATION)
            .all(|c| c.first_child().is_some_and(|v| constant_at(v, depth))),
        _ => false,
    }
}

/// `allowed.Contains(x) ? x : "Name"`: the value is one of a list, or a constant.
fn allow_listed(condition: SyntaxNode<'_>, yes: SyntaxNode<'_>, no: SyntaxNode<'_>) -> bool {
    let Some(call) = Call::of(unparen(condition)).filter(|c| c.named("Contains")) else { return false };
    let Some(checked) = call.arguments().next() else { return false };
    unparen(checked).text() == unparen(yes).text() && constant_at(no, 3)
}

/// Whether a name refers to a field or local declared `const`.
fn declared_const(expr: SyntaxNode<'_>) -> bool {
    if expr.kind() != NAME_REF {
        return false;
    }
    let Some(name) = expr.child_token(IDENT) else { return false };
    let Some(declared) = crate::types::declaration(expr, name.text()) else { return false };
    declared
        .ancestors()
        .take(3)
        .find(|a| a.kind() == FIELD_DECL || a.kind() == LOCAL_DECL)
        .is_some_and(|holder| {
            holder
                .tokens()
                .take_while(|t| t.text_range().start < declared.text_range().start)
                .any(|t| t.kind() == CONST_KW)
        })
}

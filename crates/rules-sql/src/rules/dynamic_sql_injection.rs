use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    ARG_LIST, ASSIGN_STMT, ASSIGNMENT, BINARY_EXPR, CALL_EXPR, DATA_TYPE, EXEC_STMT, NAME_REF, NAMED_ARG,
    OPEN_STMT, PAREN_EXPR, PIPE2, PLUS, SELECT_ITEM, VAR_DECL, VARIABLE_REF,
};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;
use crate::flow::{own_nodes, routine_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{binary, call_args, call_name, normalize, unparen};

/// Dynamic SQL built by pasting a routine's parameter into the statement text, as in
/// `EXECUTE IMMEDIATE 'DELETE FROM t WHERE name = ''' || p_name || ''''` or
/// `EXEC('SELECT * FROM ' + @table)`: a caller who controls the parameter controls the
/// statement, which is SQL injection. Bind variables (`USING`, `sp_executesql` parameters,
/// `format('%L')`) pass values without that risk; names can go through a quoting function.
///
/// The parameter may reach the statement directly or through a local variable assigned
/// in the same routine. Parameters of numeric and date types, and values passed through
/// a quoting function such as `QUOTENAME`, `quote_ident`, `quote_literal` or
/// `DBMS_ASSERT`, are not counted.
pub(crate) struct DynamicSqlInjection(RuleInfo);

impl DynamicSqlInjection {
    pub(crate) fn new() -> Self {
        Self(info(
            "dynamic-sql-injection",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-89"],
            "dynamic SQL is built by concatenating a routine parameter into the statement text",
        ))
    }
}

impl Default for DynamicSqlInjection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DynamicSqlInjection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut executed: Vec<SyntaxNode<'_>> = Vec::new();
        for exec in cx.nodes_of(EXEC_STMT) {
            executed.extend(executed_text(exec));
        }
        for open in cx.nodes_of(OPEN_STMT) {
            executed.extend(open.children().filter(|c| {
                c.kind() != NAME_REF && c.kind() != ARG_LIST && c.kind() != tx0_sql::kind::SELECT_STMT
            }));
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if call_name(call).as_deref() == Some("parse")
                && cx.text_of(call).to_ascii_lowercase().starts_with("dbms_sql")
            {
                executed.extend(call_args(call).into_iter().nth(1));
            }
        }
        for text in executed {
            let Some(routine) = routine_of(text) else { continue };
            let mut seen = Vec::new();
            if let Some(param) = tainted(&scopes, routine, text, &mut seen) {
                let name = String::from_utf8_lossy(param.name.text()).into_owned();
                super::report(cx, text, format!("the parameter `{name}` is pasted into dynamic SQL"))
                    .label(param.node, "declared here")
                    .note("pass the value as a bind parameter, or quote it with a quoting function")
                    .emit();
            }
        }
    }
}

/// The expressions a dynamic statement executes as SQL text: the operand of `EXECUTE
/// IMMEDIATE`, of T-SQL's `EXEC (...)`, of PL/pgSQL's `EXECUTE`, and the statement
/// argument of `sp_executesql`.
fn executed_text(exec: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let Some(first) = exec.first_child() else { return Vec::new() };
    if exec.child_token(tx0_sql::kind::IMMEDIATE_KW).is_some() || first.kind() == PAREN_EXPR {
        return vec![first];
    }
    if first.kind() == tx0_sql::kind::OBJECT_NAME {
        if crate::syntax::last_part(first).as_deref() != Some("sp_executesql") {
            return Vec::new();
        }
        let argument = exec.child(ARG_LIST).and_then(|a| a.children().next());
        return argument
            .map(|a| if a.kind() == NAMED_ARG { a.children().last().unwrap_or(a) } else { a })
            .into_iter()
            .collect();
    }
    let postgres_body = matches!(crate::syntax::dialect(exec), tx0_sql::Dialect::Postgres)
        && crate::syntax::in_procedural_code(exec);
    if postgres_body { vec![first] } else { Vec::new() }
}

/// The parameter whose value flows into an expression through concatenation, directly
/// or through local variables assigned in the routine.
fn tainted<'a>(
    scopes: &Scopes<'a>,
    routine: SyntaxNode<'a>,
    expr: SyntaxNode<'a>,
    seen: &mut Vec<String>,
) -> Option<Decl<'a>> {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == BINARY_EXPR => {
            let b = binary(expr)?;
            if b.op.kind() != PIPE2 && b.op.kind() != PLUS {
                return None;
            }
            tainted_operand(scopes, routine, b.left, seen)
                .or_else(|| tainted_operand(scopes, routine, b.right, seen))
        }
        k if k == CALL_EXPR && call_name(expr).as_deref() == Some("concat") => {
            call_args(expr).into_iter().find_map(|a| tainted_operand(scopes, routine, a, seen))
        }
        k if k == NAME_REF || k == VARIABLE_REF => through_variable(scopes, routine, expr, seen),
        _ => None,
    }
}

fn tainted_operand<'a>(
    scopes: &Scopes<'a>,
    routine: SyntaxNode<'a>,
    operand: SyntaxNode<'a>,
    seen: &mut Vec<String>,
) -> Option<Decl<'a>> {
    let operand = unparen(operand);
    match operand.kind() {
        k if k == NAME_REF || k == VARIABLE_REF => {
            let token = single_name(operand)?;
            let decl = scopes.resolve(token)?;
            if decl.kind == DeclKind::Parameter && text_type(&decl) {
                return Some(decl);
            }
            through_variable(scopes, routine, operand, seen)
        }
        k if k == BINARY_EXPR || k == CALL_EXPR && call_name(operand).as_deref() == Some("concat") => {
            tainted(scopes, routine, operand, seen)
        }
        k if k == CALL_EXPR => {
            let name = call_name(operand)?;
            if SANITIZERS.contains(&name.as_str()) || cx_sanitized(operand) {
                return None;
            }
            // Conversions and string functions keep the text of their argument.
            if PASS_THROUGH.contains(&name.as_str()) {
                return call_args(operand)
                    .into_iter()
                    .find_map(|a| tainted_operand(scopes, routine, a, seen));
            }
            None
        }
        _ => None,
    }
}

/// Whether a call is a qualified quoting function such as `DBMS_ASSERT.ENQUOTE_NAME`.
fn cx_sanitized(call: SyntaxNode<'_>) -> bool {
    call.first_child().is_some_and(|c| crate::syntax::parts(c).iter().any(|p| p == "dbms_assert"))
}

/// A local variable whose value where it is read carries a parameter: the value of the
/// last assignment before the read, in the text of the routine.
fn through_variable<'a>(
    scopes: &Scopes<'a>,
    routine: SyntaxNode<'a>,
    reference: SyntaxNode<'a>,
    seen: &mut Vec<String>,
) -> Option<Decl<'a>> {
    let token = single_name(reference)?;
    let decl = scopes.resolve(token)?;
    if decl.kind != DeclKind::Local {
        return None;
    }
    let name = normalize(token.text());
    if seen.contains(&name) || seen.len() > 8 {
        return None;
    }
    seen.push(name.clone());
    let read_at = reference.text_range().start;
    let mut last: Option<SyntaxNode<'a>> = None;
    for node in own_nodes(routine) {
        if node.text_range().start >= read_at {
            continue;
        }
        let value = match node.kind() {
            k if k == ASSIGN_STMT || k == ASSIGNMENT || k == SELECT_ITEM => {
                let mut children = node.children();
                let Some(target) = children.next() else { continue };
                if single_name(target).is_none_or(|t| normalize(t.text()) != name) {
                    continue;
                }
                children.next()
            }
            k if k == VAR_DECL && node == decl.node => {
                node.children().filter(|c| c.kind() != DATA_TYPE).last()
            }
            _ => None,
        };
        if let Some(value) = value
            && last.is_none_or(|l| l.text_range().start < value.text_range().start)
        {
            last = Some(value);
        }
    }
    let value = last?;
    tainted(scopes, routine, value, seen).or_else(|| tainted_operand(scopes, routine, value, seen))
}

/// The one name token of a plain name or variable reference.
fn single_name(node: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let mut tokens = node.tokens();
    let first = tokens.next()?;
    tokens.next().is_none().then_some(first)
}

/// Whether a parameter holds text, as opposed to a number or a date, which cannot carry
/// SQL.
fn text_type(decl: &Decl<'_>) -> bool {
    let Some(data_type) = decl.node.child(DATA_TYPE) else { return true };
    let name = data_type.first_token().map(|t| normalize(t.text())).unwrap_or_default();
    !NON_TEXT.contains(&name.as_str())
}

const NON_TEXT: &[&str] = &[
    "int",
    "integer",
    "bigint",
    "smallint",
    "tinyint",
    "number",
    "numeric",
    "decimal",
    "float",
    "real",
    "double",
    "money",
    "smallmoney",
    "bit",
    "boolean",
    "bool",
    "date",
    "datetime",
    "datetime2",
    "smalldatetime",
    "timestamp",
    "time",
    "uniqueidentifier",
    "uuid",
    "pls_integer",
    "binary_integer",
    "simple_integer",
    "serial",
    "bigserial",
    "int2",
    "int4",
    "int8",
    "float4",
    "float8",
    "interval",
    "oid",
    "dec",
    "natural",
    "positive",
];

const SANITIZERS: &[&str] = &[
    "quotename",
    "quote_ident",
    "quote_literal",
    "quote_nullable",
    "enquote_name",
    "enquote_literal",
    "simple_sql_name",
    "qualified_sql_name",
    "sql_object_name",
    "schema_name",
    "noop",
    "format",
];

const PASS_THROUGH: &[&str] = &[
    "upper",
    "lower",
    "trim",
    "ltrim",
    "rtrim",
    "cast",
    "convert",
    "to_char",
    "nvl",
    "coalesce",
    "isnull",
    "substr",
    "substring",
    "left",
    "right",
    "replace",
    "concat_ws",
];

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, NAME_REF, NO_SUBST_TEMPLATE, STRING, TEMPLATE_EXPR};

use super::{calls, info};
use crate::fixed::{Sink, is_fixed};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// An SQL statement assembled from strings and values, as in `` db.query(`SELECT * FROM
/// users WHERE id = ${id}`) ``, lets a value that contains quotes change the statement:
/// SQL injection. Placeholders with separate parameters, or a tagged template that the
/// driver escapes, keep values out of the statement text.
///
/// Reported is the first argument of `query`, `execute`, `exec`, `raw`, `$queryRawUnsafe`
/// and `$executeRawUnsafe` when it is a template with substitutions or a `+` concatenation
/// of literals and other values, other than constants written in upper case, and its
/// literal parts read as SQL: they start with
/// `SELECT`, `INSERT`, `UPDATE`, `DELETE`, `REPLACE`, `MERGE`, `CREATE`, `ALTER` or `DROP`
/// followed by a clause that belongs to it.
/// Statements whose values are all fixed when the code is written are left alone:
/// literals, numbers, `.length`, identifiers quoted by the driver (`escapeId`) and lists of
/// placeholders such as `ids.map(() => "?").join(", ")`.
pub(crate) struct SqlBuiltFromStrings(RuleInfo);

impl SqlBuiltFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "an SQL statement is built from a template or concatenation with values",
        ))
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
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = ["query", "execute", "exec", "raw", "$queryRawUnsafe", "$executeRawUnsafe"];
        let mut scopes = None;
        for call in calls::named(cx, &names) {
            if calls::receiver(call).is_none() {
                continue;
            }
            let Some(statement) = calls::args(call).first().map(|a| unparen(*a)) else { continue };
            let Some(literal) = built_text(statement) else { continue };
            if reads_as_sql(&literal)
                && !is_fixed(scopes.get_or_insert_with(|| Scopes::of(cx)), statement, Sink::Sql)
            {
                cx.report(statement, "values are written into this SQL statement; pass them as parameters")
                    .emit();
            }
        }
    }
}

/// The literal text of a template with substitutions or of a concatenation that mixes
/// literals with other values, with the values left out.
fn built_text(expr: SyntaxNode<'_>) -> Option<String> {
    if expr.kind() == TEMPLATE_EXPR {
        if expr.first_token().is_some_and(|t| t.kind() == NO_SUBST_TEMPLATE)
            || expr.children().all(constant_value)
        {
            return None;
        }
        let text: String = expr
            .child_tokens()
            .map(|t| String::from_utf8_lossy(t.text()).replace(['`', '$', '{', '}'], " "))
            .collect();
        return Some(text);
    }
    if expr.kind() != BINARY_EXPR || operation(expr).is_none_or(|op| op.operator != "+") {
        return None;
    }
    let mut literals = String::new();
    let mut values = 0;
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        let node = unparen(node);
        match operation(node) {
            Some(op) if node.kind() == BINARY_EXPR && op.operator == "+" => {
                stack.push(op.right);
                stack.push(op.left);
            }
            _ => match calls::string(node) {
                Some(text) => {
                    literals.push_str(&text);
                    literals.push(' ');
                }
                None if node.first_token().is_some_and(|t| t.kind() == STRING) => {}
                None => values += usize::from(!constant_value(node)),
            },
        }
    }
    (values > 0).then_some(literals)
}

/// Whether an expression is a constant: a literal, or a name in upper case such as
/// `SCHEMA_VERSION`, which by convention holds a fixed value.
fn constant_value(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF {
        return expr.text().iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_');
    }
    crate::syntax::constant(expr).is_some()
}

/// Whether text starts like an SQL statement: a verb followed by a clause of it.
fn reads_as_sql(text: &str) -> bool {
    let upper = text.trim_start().to_ascii_uppercase();
    let words: Vec<&str> =
        upper.split(|c: char| !c.is_ascii_alphanumeric() && c != '*').filter(|w| !w.is_empty()).collect();
    let Some(verb) = words.first() else { return false };
    let follows = |clause: &str| words.iter().skip(1).any(|w| *w == clause);
    match *verb {
        "SELECT" | "DELETE" => follows("FROM"),
        "INSERT" | "REPLACE" => follows("INTO"),
        "UPDATE" => follows("SET"),
        "MERGE" => follows("INTO") || follows("USING"),
        "CREATE" | "ALTER" | "DROP" => {
            follows("TABLE") || follows("INDEX") || follows("VIEW") || follows("DATABASE")
        }
        _ => false,
    }
}

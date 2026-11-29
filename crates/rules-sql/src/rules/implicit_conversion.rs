use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, EQ, FROM_CLAUSE, INT, NAME_REF, NEQ, QUERY_SPEC, STRING};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Catalog, tables};
use crate::syntax::{binary, literal_token, parts};

/// `WHERE code = 42` on a text column, or `WHERE id = 'abc'` on a number column, makes the
/// database convert one side for every row: converting the column hides it from its index,
/// and text that is not a number fails at run time or, in MySQL, compares as 0.
pub(crate) struct ImplicitConversion(RuleInfo);

impl ImplicitConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-conversion",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a column is compared with a literal of another type, which forces a conversion",
        ))
    }
}

impl Default for ImplicitConversion {
    fn default() -> Self {
        Self::new()
    }
}

const NUMERIC: &[&str] = &[
    "int",
    "integer",
    "bigint",
    "smallint",
    "tinyint",
    "numeric",
    "decimal",
    "number",
    "float",
    "real",
    "double",
    "serial",
    "bigserial",
];
const TEXT: &[&str] = &[
    "varchar",
    "char",
    "text",
    "nvarchar",
    "nchar",
    "varchar2",
    "nvarchar2",
    "character",
    "string",
    "citext",
];

impl Rule for ImplicitConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let catalog = cx.shared(Catalog::new);
        if catalog.tables.is_empty() {
            return;
        }
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if b.op.kind() != EQ && b.op.kind() != NEQ {
                continue;
            }
            let (column, literal) = if b.left.kind() == NAME_REF {
                (b.left, b.right)
            } else if b.right.kind() == NAME_REF {
                (b.right, b.left)
            } else {
                continue;
            };
            let Some(token) = literal_token(literal) else { continue };
            let Some(type_name) = column_type(&catalog, node, column) else { continue };
            let text_literal = token.kind() == STRING && token.text().starts_with(b"'");
            let number_literal = token.kind() == INT;
            let mismatch = NUMERIC.contains(&type_name.as_str())
                && text_literal
                && !token
                    .text()
                    .get(1..token.text().len().saturating_sub(1))
                    .unwrap_or_default()
                    .iter()
                    .all(|c| c.is_ascii_digit() || *c == b'.' || *c == b'-')
                || TEXT.contains(&type_name.as_str()) && number_literal;
            if mismatch {
                let name = parts(column).pop().unwrap_or_default();
                super::report(
                    cx,
                    node,
                    format!("`{name}` is `{type_name}` but is compared with a literal of another type"),
                )
                .emit();
            }
        }
    }
}

/// The declared type of a column of the single table of the query around a comparison.
fn column_type(catalog: &Catalog, comparison: SyntaxNode<'_>, column: SyntaxNode<'_>) -> Option<String> {
    let spec = comparison.ancestors().find(|a| a.kind() == QUERY_SPEC)?;
    let found = tables(spec.child(FROM_CLAUSE)?);
    let [table] = found.as_slice() else { return None };
    let definition = catalog.table(table.name.as_deref()?)?;
    let name = parts(column).pop()?;
    definition.column(&name).map(|c| c.type_name.clone())
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BINARY_EXPR, CALL_EXPR, EQ, GT, GT_EQ, LT, LT_EQ, NAME_REF, WHERE_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{binary, call_args, call_name, is_constant};

/// `WHERE UPPER(email) = 'X'` or `WHERE YEAR(created) = 2024`: a function applied to a
/// column hides the column from its index, so the condition is checked on every row. A
/// range on the bare column, or an index on the expression, lets the index work.
pub(crate) struct FunctionOnColumn(RuleInfo);

impl FunctionOnColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-on-column",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a `WHERE` condition applies a function to a column before comparing it with a constant",
        ))
    }
}

impl Default for FunctionOnColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionOnColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if ![EQ, LT, GT, LT_EQ, GT_EQ].contains(&b.op.kind()) {
                continue;
            }
            let wrapped = |call: SyntaxNode<'_>, other: SyntaxNode<'_>| {
                call.kind() == CALL_EXPR
                    && is_constant(other)
                    && call_name(call).is_some_and(|n| WRAPPERS.contains(&n.as_str()))
                    && call_args(call).iter().any(|a| a.kind() == NAME_REF)
            };
            let call = if wrapped(b.left, b.right) {
                b.left
            } else if wrapped(b.right, b.left) {
                b.right
            } else {
                continue;
            };
            // Asked last, since it walks up the whole tree.
            if node.ancestors().all(|a| a.kind() != WHERE_CLAUSE) {
                continue;
            }
            let name = call_name(call).unwrap_or_default();
            super::report(cx, call, format!("`{name}` on the column keeps an index on it from being used"))
                .emit();
        }
    }
}

const WRAPPERS: &[&str] = &[
    "upper",
    "lower",
    "trim",
    "ltrim",
    "rtrim",
    "year",
    "month",
    "day",
    "date",
    "datepart",
    "convert",
    "cast",
    "to_char",
    "to_date",
    "trunc",
    "substring",
    "substr",
    "left",
    "right",
    "isnull",
    "coalesce",
    "nvl",
    "date_trunc",
    "extract",
    "abs",
    "round",
    "floor",
    "ceil",
    "length",
    "len",
];

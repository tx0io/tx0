use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AND_KW, BINARY_EXPR, COMPARE_EXPR, EXPR_STMT, LIST_EXPR, LITERAL, OR_KW, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::unparen;

use super::info;

/// `x == 1` on a line of its own, `total + 1` or a bare number does nothing; usually an
/// assignment or an `assert` was meant. Docstrings, `...` and names alone are left alone, as
/// are files that look like notebooks or doctest examples.
pub(crate) struct StatementWithoutEffect(RuleInfo);

impl StatementWithoutEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "statement-without-effect",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an expression statement compares, computes or names a literal and throws the result away",
        ))
    }
}

impl Default for StatementWithoutEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatementWithoutEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().map(unparen) else { continue };
            let what = match expr.kind() {
                k if k == COMPARE_EXPR => "this comparison",
                k if k == BINARY_EXPR => {
                    if expr.child_tokens().any(|t| t.kind() == AND_KW || t.kind() == OR_KW) {
                        continue;
                    }
                    "this arithmetic"
                }
                k if k == LITERAL
                    && expr.text() != b"..."
                    && expr.first_token().is_some_and(|t| {
                        t.kind() == tx0_python::kind::INT || t.kind() == tx0_python::kind::FLOAT
                    }) =>
                {
                    "this number"
                }
                k if (k == TUPLE_EXPR || k == LIST_EXPR)
                    && expr.children().all(|c| c.kind() == LITERAL)
                    && expr.first_child().is_some() =>
                {
                    "this display"
                }
                _ => continue,
            };
            if expr.descendants().any(|n| {
                n.kind() == tx0_python::kind::CALL_EXPR
                    || n.kind() == tx0_python::kind::AWAIT_EXPR
                    || n.kind() == tx0_python::kind::YIELD_EXPR
            }) {
                continue;
            }
            cx.report(stmt, format!("{what} is computed and thrown away")).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, EQ2, NAME, NAME_REF, NEQ, OPERATOR_DECL, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{is_null, one_line, operation, unparen};

use super::info;

/// Inside `operator ==(Money a, Money b)`, the test `a == null` calls the same operator
/// again, which tests `a == null` again, without end. Comparing references with
/// `ReferenceEquals(a, null)` or `a is null` avoids the recursion. The rule reports `==` and
/// `!=` between a parameter and `null` inside such an operator, and the operator's own
/// comparison of its two parameters, unless an operand is cast. Only operators that take the
/// declaring type itself are looked at; the runtime declares operators on its primitives
/// whose bodies are the built-in comparison.
pub(crate) struct RecursiveEqualityOperator(RuleInfo);

impl RecursiveEqualityOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "recursive-equality-operator",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an `==` or `!=` operator compares its own operands with `==` or `!=`, which calls itself until the stack overflows",
        ))
    }
}

impl Default for RecursiveEqualityOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecursiveEqualityOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["operator"]) {
            return;
        }
        for op_decl in cx.nodes_of(OPERATOR_DECL) {
            if !op_decl.child_tokens().any(|t| t.kind() == EQ2 || t.kind() == NEQ) {
                continue;
            }
            let params: Vec<&[u8]> = op_decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .filter_map(|p| p.child(NAME).map(tx0_syntax::SyntaxNode::text))
                .collect();
            let is_param = |n: tx0_syntax::SyntaxNode<'_>| n.kind() == NAME_REF && params.contains(&n.text());
            let owner =
                crate::syntax::enclosing_type(op_decl).map(crate::syntax::name_text).unwrap_or_default();
            let own_type = op_decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .any(|p| {
                    crate::types::type_child(p)
                        .map(crate::types::type_text)
                        .is_some_and(|t| t.trim_end_matches('?') == owner)
                });
            if !own_type {
                continue;
            }
            for expr in op_decl.descendants().filter(|n| n.kind() == BINARY_EXPR) {
                let Some(op) = operation(expr) else { continue };
                if op.operator != "==" && op.operator != "!=" {
                    continue;
                }
                let (l, r) = (op.left, op.right);
                let own = op_decl.child_tokens().any(|t| t.text() == op.operator.as_bytes());
                let recursive = (is_param(l) && (is_null(r) || (own && is_param(unparen(r)))))
                    || (is_param(r) && is_null(l));
                if recursive {
                    let shown = one_line(cx, expr);
                    cx.report(expr, format!("`{shown}` calls this operator again"))
                        .note("compare with `ReferenceEquals` or `is null`")
                        .emit();
                }
            }
        }
    }
}

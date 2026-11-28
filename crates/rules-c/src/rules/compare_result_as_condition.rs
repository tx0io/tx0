use tx0_c::kind::{AMP2, BANG, BINARY_EXPR, CONDITIONAL_EXPR, IF_STMT, PIPE2, PREFIX_EXPR, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, operation, unparen};

/// `if (strcmp(a, b))` or `if (!memcmp(p, q, n))`: these functions return 0 when their
/// operands are equal, so used as a truth value the test reads as the opposite of what it
/// does. Comparing the result with 0, `strcmp(a, b) != 0`, says which way it goes.
pub(crate) struct CompareResultAsCondition(RuleInfo);

impl CompareResultAsCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-result-as-condition",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the result of `strcmp` or `memcmp` is used as a truth value, which is true when the operands differ",
        ))
    }
}

impl Default for CompareResultAsCondition {
    fn default() -> Self {
        Self::new()
    }
}

const COMPARE: &[&[u8]] = &[b"strcmp", b"strncmp", b"memcmp", b"strcasecmp", b"strncasecmp"];

impl Rule for CompareResultAsCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut conditions: Vec<SyntaxNode<'_>> = Vec::new();
        for kind in [IF_STMT, WHILE_STMT, CONDITIONAL_EXPR] {
            conditions.extend(cx.nodes_of(kind).filter_map(SyntaxNode::first_child));
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            if let Some(op) = operation(expr).filter(|o| o.op() == AMP2 || o.op() == PIPE2) {
                conditions.extend([op.left, op.right]);
            }
        }
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.child_token(BANG).is_some() {
                conditions.extend(expr.first_child());
            }
        }
        conditions.sort_by_key(|n| n.id());
        conditions.dedup();
        for condition in conditions {
            let condition = unparen(condition);
            let Some(call) = Call::of(condition) else { continue };
            if !COMPARE.contains(&call.name()) || !library_function(&scopes, call.name()) {
                continue;
            }
            if !as_written(&scopes, condition) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                condition,
                format!("`{name}` returns 0 for equal operands, so as a truth value it means they differ"),
            )
            .note("compare the result with 0 to say which way the test goes")
            .emit();
        }
    }
}

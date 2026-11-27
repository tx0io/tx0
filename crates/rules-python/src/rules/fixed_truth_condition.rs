use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    CONDITIONAL_EXPR, DICT_EXPR, ELIF_CLAUSE, IF_STMT, LAMBDA_EXPR, LIST_EXPR, LITERAL, SET_EXPR, STRING_LIT,
    TUPLE_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::keyword_constant;
use crate::syntax::{one_line, unparen};

/// `if "debug":`, `x if [] else y`: a condition that is a literal or a display has the
/// same truth value every time, so one branch never runs. It is usually a name or a call
/// that lost its parts.
///
/// `True`, `False`, `None`, `0` and `1` as conditions are left alone, since they switch
/// code on and off on purpose, and so are `while` loops, where `while True` is a loop
/// that ends with `break`.
pub(crate) struct FixedTruthCondition(RuleInfo);

impl FixedTruthCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixed-truth-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `if` or ternary tests a literal, so the same branch runs every time",
        ))
    }
}

impl Default for FixedTruthCondition {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a condition always has the same truth value, without being one of the usual
/// switches.
fn constant(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    let kind = node.kind();
    if kind == LITERAL {
        if keyword_constant(node).is_some() {
            return false;
        }
        return !matches!(node.text(), b"0" | b"1");
    }
    [STRING_LIT, LIST_EXPR, DICT_EXPR, SET_EXPR, TUPLE_EXPR, LAMBDA_EXPR].contains(&kind)
        && (kind != STRING_LIT || node.first_child().is_none())
}

impl Rule for FixedTruthCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [IF_STMT, ELIF_CLAUSE] {
            for stmt in cx.nodes_of(kind) {
                if let Some(condition) = stmt.first_child().filter(|c| constant(*c)) {
                    found.push(condition);
                }
            }
        }
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            if let Some(condition) = expr.children().nth(1).filter(|c| constant(*c)) {
                found.push(condition);
            }
        }
        found.sort_by_key(|n| n.id());

        for condition in found {
            let shown = one_line(cx, condition);
            cx.report(condition, format!("the condition `{shown}` has the same truth value every time"))
                .emit();
        }
    }
}

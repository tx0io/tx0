use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, BINARY_EXPR, PERCENT, PERCENT_EQ};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{int_value, operator};

/// `i % 1 == 0`: the remainder of an integer divided by 1 is always 0, so the expression
/// does not depend on `i`. Another divisor, often 2 or a variable, was meant.
///
/// Reported are `%` and `%=` with the integer literal `1` as the divisor.
pub(crate) struct ModuloOne(RuleInfo);

impl ModuloOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "modulo-one",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a remainder is taken of a division by 1, which is always 0",
        ))
    }
}

impl Default for ModuloOne {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ModuloOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR, ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operator(expr) == Some(PERCENT) && expr.children().nth(1).and_then(int_value) == Some(1) {
                found.push(expr);
            }
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let divisor = stmt
                .children()
                .nth(1)
                .filter(|l| l.children().count() == 1)
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if stmt.child_token(PERCENT_EQ).is_some() && divisor.and_then(int_value) == Some(1) {
                found.push(stmt);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for node in found {
            cx.report(node, "the remainder of a division by 1 is always 0").emit();
        }
    }
}

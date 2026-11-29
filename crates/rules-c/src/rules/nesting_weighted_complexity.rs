use tx0_c::kind::{
    AMP2, BINARY_EXPR, CONDITIONAL_EXPR, DO_STMT, ELSE_KW, FOR_STMT, FUNCTION_DEF, GOTO_STMT, IF_STMT, PIPE2,
    SWITCH_STMT, WHILE_STMT,
};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{defined_name, info_with};
use crate::syntax::operation;

/// A function that is hard to follow, by a measure of how much a reader has to keep in
/// mind, rather than how many paths there are. tx0 counts:
///
/// - 1 for each `if`, `else if`, `else`, `switch`, loop, conditional expression and `goto`;
/// - for each `if`, `switch`, loop and conditional expression, 1 more for every one of
///   these it is nested in, since nested decisions are harder to follow than ones in a row;
/// - 1 for each run of the same logical operator in a condition, so `a && b && c` counts
///   1 and `a && b || c` counts 2.
///
/// The maximum is the parameter `max`, 25 by default.
pub(crate) struct NestingWeightedComplexity(RuleInfo);

impl NestingWeightedComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-weighted-complexity",
            Tier::All,
            &["maintainability"],
            "a function is harder to follow than the configured maximum, counting nesting and breaks in its flow",
            &[("max", 25, "the highest score a function may have")],
        ))
    }
}

impl Default for NestingWeightedComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestingWeightedComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            let score = score(body);
            if score <= max {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` scores {score} for how hard it is to follow, more than {max}"))
                .note("move parts into functions of their own, or return early to flatten the nesting")
                .emit();
        }
    }
}

fn score(body: SyntaxNode<'_>) -> i64 {
    let mut total = 0;
    let mut stack: Vec<(SyntaxNode<'_>, i64)> = vec![(body, 0)];
    while let Some((node, depth)) = stack.pop() {
        let kind = node.kind();
        if kind == FUNCTION_DEF {
            continue;
        }
        let else_if = kind == IF_STMT
            && node.parent().is_some_and(|p| {
                p.kind() == IF_STMT && p.child_token(ELSE_KW).is_some() && p.children().last() == Some(node)
            });
        let nesting = [IF_STMT, SWITCH_STMT, FOR_STMT, WHILE_STMT, DO_STMT, CONDITIONAL_EXPR].contains(&kind);
        let mut inner = depth;
        if nesting {
            total += if else_if { 1 } else { 1 + depth };
            inner = if else_if { depth } else { depth + 1 };
        }
        if kind == IF_STMT
            && node.child_token(ELSE_KW).is_some()
            && node.children().last().is_some_and(|e| e.kind() != IF_STMT)
        {
            total += 1;
        }
        if kind == GOTO_STMT {
            total += 1;
        }
        if kind == BINARY_EXPR
            && let Some(op) = operation(node).filter(|o| o.op() == AMP2 || o.op() == PIPE2)
        {
            // A run of one operator counts once, at its top.
            let continues = node.parent().and_then(operation).is_some_and(|p| p.op() == op.op());
            if !continues {
                total += 1 + runs_below(node, op.op());
            }
            continue;
        }
        for child in node.children() {
            let child_depth = if else_if && Some(child) == node.children().next() { depth } else { inner };
            stack.push((child, child_depth));
        }
    }
    total
}

/// The runs of a different logical operator inside a run of `op`, each counting once.
fn runs_below(node: SyntaxNode<'_>, op: tx0_syntax::SyntaxKind) -> i64 {
    let mut count = 0;
    let mut stack: Vec<(SyntaxNode<'_>, tx0_syntax::SyntaxKind)> = node.children().map(|c| (c, op)).collect();
    while let Some((n, outer)) = stack.pop() {
        let mut current = outer;
        if n.kind() == BINARY_EXPR
            && let Some(o) = operation(n).filter(|o| o.op() == AMP2 || o.op() == PIPE2)
        {
            if o.op() != outer {
                count += 1;
            }
            current = o.op();
        }
        stack.extend(n.children().map(|c| (c, current)));
    }
    count
}

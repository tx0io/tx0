use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::{
    AMP_AMP, BINARY_EXPR, BLOCK, BREAK_STMT, CONTINUE_STMT, FOR_STMT, FUNC_DECL, FUNC_LIT, GOTO_STMT, IDENT,
    IF_STMT, PIPE_PIPE, SELECT_STMT, SWITCH_STMT, TYPE_SWITCH_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::operator;

/// Counting paths treats a flat list of cases like a deep tangle of loops in conditions,
/// although the second is much harder to follow. This measure weighs each branch by how
/// deeply it is nested, so it grows with the effort of reading the function rather than
/// with the number of its tests.
///
/// The measure is defined for tx0 as follows. Each `if`, `else if`, `else`, `switch`,
/// type switch, `select` and `for` adds one; `if`, `switch`, `select` and `for` add one
/// more for every one of those statements and function literals they are nested in. A
/// `goto`, and a `break` or `continue` with a label, add one. In a condition, each run of
/// the same boolean operator adds one, so `a && b && c` adds one and `a && b || c` two.
/// Function literals count toward the function they are written in. The maximum is the
/// parameter `max_complexity`, 15 by default.
pub(crate) struct NestingWeightedComplexity(RuleInfo);

impl NestingWeightedComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "nesting-weighted-complexity",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function's branches, weighted by how deeply they are nested, exceed the configured maximum",
        );
        info.params = vec![Param {
            name: "max_complexity".to_owned(),
            default: ParamValue::Integer(15),
            description: "the highest nesting-weighted complexity a function may have".to_owned(),
        }];
        Self(info)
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
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = u64::try_from(cx.integer("max_complexity")).unwrap_or(u64::MAX);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(body) = function.child(BLOCK) else { continue };
            let score = complexity(body);
            if score <= max {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(function),
                format!("`{shown}` has a nesting-weighted complexity of {score}, more than {max}"),
            )
            .emit();
        }
    }
}

/// The measure of a function body. The walk keeps its own stack, with the nesting of
/// each node, since bodies can nest as deeply as their input.
fn complexity(body: SyntaxNode<'_>) -> u64 {
    let mut score = 0u64;
    let mut stack: Vec<(SyntaxNode<'_>, u64)> = body.children().map(|c| (c, 0)).collect();
    while let Some((node, nesting)) = stack.pop() {
        let kind = node.kind();
        let mut inner = nesting;
        if kind == IF_STMT {
            // An `else if` continues the chain at the same nesting, without the extra weight.
            let continues = node.parent().is_some_and(|p| p.kind() == IF_STMT);
            score += if continues { 1 } else { 1 + nesting };
            // A final `else` block adds one.
            let blocks = node.children().filter(|c| c.kind() == BLOCK).count();
            if blocks == 2 {
                score += 1;
            }
            // An `else if` keeps the nesting of the head of its chain; the blocks are one deeper.
            for child in node.children() {
                let depth = if child.kind() == IF_STMT { nesting } else { nesting + 1 };
                stack.push((child, depth));
            }
            continue;
        }
        if [SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT, FOR_STMT].contains(&kind) {
            score += 1 + nesting;
            inner = nesting + 1;
        } else if kind == FUNC_LIT {
            inner = nesting + 1;
        } else if kind == GOTO_STMT
            || ((kind == BREAK_STMT || kind == CONTINUE_STMT) && node.child_token(IDENT).is_some())
        {
            score += 1;
        } else if kind == BINARY_EXPR && is_logical(node) && !parent_logical(node) {
            score += runs(node);
        }
        stack.extend(node.children().map(|c| (c, inner)));
    }
    score
}

fn is_logical(node: SyntaxNode<'_>) -> bool {
    matches!(operator(node), Some(op) if op == AMP_AMP || op == PIPE_PIPE)
}

/// Whether a logical expression is an operand of another, without parentheses between.
fn parent_logical(node: SyntaxNode<'_>) -> bool {
    node.parent().is_some_and(|p| p.kind() == BINARY_EXPR && is_logical(p))
}

/// The number of runs of the same operator in a chain of `&&` and `||`. Parenthesized
/// parts are chains of their own, counted when the walk reaches them.
fn runs(node: SyntaxNode<'_>) -> u64 {
    let mut operators = Vec::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind() == BINARY_EXPR && is_logical(n) {
            operators.extend(operator(n));
            let mut children: Vec<_> = n.children().collect();
            children.reverse();
            stack.extend(children);
        }
    }
    let mut count = 0;
    let mut previous = None;
    for op in operators {
        if Some(op) != previous {
            count += 1;
            previous = Some(op);
        }
    }
    count
}

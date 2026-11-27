use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    AMP2, BINARY_EXPR, BREAK_STMT, CATCH_CLAUSE, CONDITIONAL_EXPR, CONTINUE_STMT, DO_STMT, ELSE_KW,
    FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, IF_STMT, PIPE2, QUESTION2, SWITCH_STMT, WHILE_STMT,
};

use super::{info, shape};

/// Counting branches treats a flat list of cases like the same number of conditions nested
/// in one another, though the nested ones are much harder to follow. This measure weighs
/// each branch by how deep it sits.
///
/// tx0 computes it like this, for each function on its own:
///
/// - an `if`, conditional expression, `switch`, loop or `catch` clause adds one, plus one
///   for each of these statements and expressions it is nested in;
/// - an `else if` and an `else` add one, without weight, as they continue a chain;
/// - a chain of logical operators adds one for each run of the same operator, so `a && b
///   && c` adds one and `a && b || c` adds two;
/// - a `break` or `continue` to a label adds one, as it jumps across the structure.
///
/// Nested functions are measured on their own. The limit is the parameter `max` (25 by
/// default).
pub(crate) struct NestingWeightedComplexity(RuleInfo);

impl NestingWeightedComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "nesting-weighted-complexity",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function's branches, weighted by how deeply they are nested, add up to more than the configured maximum",
        );
        info.params =
            vec![shape::integer_param("max", 25, "the highest weighted branch count of a function")];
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

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let functions: Vec<_> = shape::functions(cx).collect();
        for function in functions {
            let Some(body) = shape::body(function) else { continue };
            let score = score(body);
            if score <= max {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message = format!(
                "{} has a nesting-weighted complexity of {score}, more than {max}",
                shape::function_label(function)
            );
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}

const NESTING: [tx0_syntax::SyntaxKind; 8] =
    [CONDITIONAL_EXPR, SWITCH_STMT, FOR_STMT, FOR_IN_STMT, FOR_OF_STMT, WHILE_STMT, DO_STMT, CATCH_CLAUSE];

fn score(body: SyntaxNode<'_>) -> usize {
    if shape::is_function(body) {
        return 0;
    }
    let mut total = 0;
    let mut stack = vec![(body, 0usize)];
    while let Some((node, nesting)) = stack.pop() {
        let kind = node.kind();
        if kind == IF_STMT {
            let else_if = is_else_if(node);
            total += if else_if { 1 } else { 1 + nesting };
            let parts: Vec<_> = node.children().collect();
            if let Some(condition) = parts.first() {
                stack.push((*condition, nesting));
            }
            if let Some(then) = parts.get(1) {
                stack.push((*then, nesting + 1));
            }
            if let Some(otherwise) = parts.get(2) {
                if otherwise.kind() == IF_STMT {
                    stack.push((*otherwise, nesting));
                } else {
                    total += 1;
                    stack.push((*otherwise, nesting + 1));
                }
            }
            continue;
        }
        let mut inner = nesting;
        if NESTING.contains(&kind) {
            total += 1 + nesting;
            inner += 1;
        } else if kind == BINARY_EXPR
            && logical(node).is_some()
            && node.parent().is_none_or(|p| logical(p).is_none())
        {
            total += runs(node);
        } else if (kind == BREAK_STMT || kind == CONTINUE_STMT) && node.first_child().is_some() {
            total += 1;
        }
        for child in node.children() {
            if !shape::is_function(child) {
                stack.push((child, inner));
            }
        }
    }
    total
}

/// The logical operator of a binary expression, if it has one.
fn logical(node: SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxToken<'_>> {
    if node.kind() != BINARY_EXPR {
        return None;
    }
    node.child_tokens().find(|t| [AMP2, PIPE2, QUESTION2].contains(&t.kind()))
}

/// The number of runs of equal operators in a chain of logical operators, read left to
/// right.
fn runs(root: SyntaxNode<'_>) -> usize {
    let mut operators = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(op) = logical(node) {
            operators.push((op.text_range().start, op.kind()));
            stack.extend(node.children());
        }
    }
    operators.sort_unstable();
    operators.windows(2).filter(|w| w[0].1 != w[1].1).count() + usize::from(!operators.is_empty())
}

/// Whether an `if` statement is the `else` branch of another.
fn is_else_if(statement: SyntaxNode<'_>) -> bool {
    statement.parent().is_some_and(|p| {
        p.kind() == IF_STMT
            && p.child_token(ELSE_KW).is_some_and(|e| e.text_range().start < statement.text_range().start)
    })
}

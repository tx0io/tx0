use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info_with;
use crate::syntax::*;

/// Cyclomatic complexity counts paths; this measure counts how hard the code is to read.
/// Each `if`, `when`, loop and `catch` adds 1, plus 1 for every structure, lambda or local
/// function it is nested in; an `else if` adds 1 without the nesting. Each run of the same
/// `&&` or `||` in a condition adds 1, and so does a jump to a label. The maximum is the
/// parameter `max`, 15 by default.
pub(crate) struct CognitiveComplexity(RuleInfo);

impl CognitiveComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-weighted-complexity",
            Tier::Recommended,
            &["maintainability"],
            "a function is harder to follow than the configured maximum, counting branches by how deeply they are nested",
            &[("max", 15, "the highest cognitive complexity a function may have")],
        ))
    }
}

impl Default for CognitiveComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CognitiveComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut found = Vec::new();
        for decl in cx.nodes_of(FUN_DECL) {
            if is_local(decl) {
                continue;
            }
            let (Some(name), Some(body)) = (decl.child(NAME), function_body(decl)) else { continue };
            let score = cognitive(body);
            if score > max {
                found.push((name, score));
            }
        }
        for (name, score) in found {
            cx.report(
                name,
                format!("`{}` has a cognitive complexity of {score}, more than {max}", text(name)),
            )
            .note("move nested branches into functions of their own")
            .emit();
        }
    }
}

/// The cognitive complexity of a function body, walked with a stack of its own.
fn cognitive(body: tx0_syntax::SyntaxNode<'_>) -> usize {
    let mut score = 0;
    let mut stack = vec![(body, 0usize)];
    while let Some((node, depth)) = stack.pop() {
        let mut inner = depth;
        match node.kind() {
            IF_EXPR => {
                let else_if = node.parent().is_some_and(|p| {
                    p.kind() == IF_EXPR && if_branches(p).1.is_some_and(|e| e.id() == node.id())
                });
                if else_if {
                    score += 1;
                } else {
                    score += 1 + depth;
                    inner = depth + 1;
                }
            }
            WHEN_EXPR | FOR_STMT | WHILE_STMT | DO_WHILE_STMT | CATCH_CLAUSE => {
                score += 1 + depth;
                inner = depth + 1;
            }
            LAMBDA_EXPR | ANON_FUN | FUN_DECL => inner = depth + 1,
            CLASS_DECL | OBJECT_DECL | OBJECT_LITERAL => continue,
            BREAK_EXPR | CONTINUE_EXPR if node.child_token(AT).is_some() => score += 1,
            BINARY_EXPR if logical(node) && !node.parent().is_some_and(logical) => {
                score += operator_runs(node);
            }
            _ => {}
        }
        // An `else if` keeps the depth of the `if` it continues.
        let else_branch = (node.kind() == IF_EXPR).then(|| if_branches(node).1).flatten();
        for child in node.children() {
            let child_depth = if else_branch.is_some_and(|e| e.id() == child.id()) && child.kind() == IF_EXPR
            {
                depth
            } else {
                inner
            };
            stack.push((child, child_depth));
        }
    }
    score
}

fn logical(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && operator(node).is_some_and(|op| matches!(op.kind(), AMP2 | PIPE2))
}

/// The number of runs of the same operator in a chain of `&&` and `||`, in source order.
fn operator_runs(chain: tx0_syntax::SyntaxNode<'_>) -> usize {
    let mut operators = Vec::new();
    let mut stack = vec![chain];
    while let Some(node) = stack.pop() {
        if !logical(node) {
            continue;
        }
        if let Some(op) = operator(node) {
            operators.push((op.text_range().start, op.kind()));
        }
        stack.extend(node.children());
    }
    operators.sort_by_key(|(at, _)| *at);
    let mut runs = 0;
    let mut last = None;
    for (_, kind) in operators {
        if last != Some(kind) {
            runs += 1;
            last = Some(kind);
        }
    }
    runs
}

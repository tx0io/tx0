use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::metrics::functions;
use crate::syntax::{CLASSES, FUNCTIONS};

rule! {
    /// A function that is harder to follow than the maximum, 15 by default, measured the
    /// way tx0 counts it: every `if`, `elseif`, `else`, loop, `switch`, `match`, `catch`,
    /// conditional operator and `goto` adds one, plus one for each level of nesting it is
    /// written at; every run of `&&` or `||` adds one, and so does a jump to a label or an
    /// outer loop. Unlike the cyclomatic count, nesting weighs more than a flat list of
    /// cases. The maximum is the parameter `max`.
    CognitiveComplexity,
    "cognitive-complexity",
    Strict,
    ["maintainability"],
    "a function is harder to follow than the configured maximum",
    params: [("max", 15, "the highest score a function may have")],
}

/// The score of a function body, walked with a work list of nodes and their nesting.
fn score(function: SyntaxNode<'_>) -> u64 {
    let mut total = 0u64;
    let mut work: Vec<(SyntaxNode<'_>, u64)> = function.children().map(|c| (c, 0)).collect();
    while let Some((node, nesting)) = work.pop() {
        let kind = node.kind();
        if FUNCTIONS.contains(&kind) || CLASSES.contains(&kind) {
            continue;
        }
        let nests = matches!(
            kind,
            IF_STMT
                | WHILE_STMT
                | DO_STMT
                | FOR_STMT
                | FOREACH_STMT
                | SWITCH_STMT
                | MATCH_EXPR
                | CATCH_CLAUSE
                | CONDITIONAL_EXPR
        );
        if nests {
            total += 1 + nesting;
        }
        match kind {
            ELSEIF_CLAUSE | ELSE_CLAUSE if node.first_child().is_none_or(|c| c.kind() != IF_STMT) => {
                total += 1;
            }
            GOTO_STMT => total += 1,
            BREAK_STMT | CONTINUE_STMT if node.first_child().is_some() => total += 1,
            BINARY_EXPR => {
                let op = node.child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
                let logical =
                    |k: Option<tx0_syntax::SyntaxKind>| matches!(k, Some(AMP2 | PIPE2 | AND_KW | OR_KW));
                // A run of the same operator counts once: only where the parent differs.
                let parent_op = node
                    .parent()
                    .filter(|p| p.kind() == BINARY_EXPR)
                    .and_then(|p| p.child_tokens().next())
                    .map(tx0_syntax::SyntaxToken::kind);
                if logical(op) && parent_op != op {
                    total += 1;
                }
            }
            _ => {}
        }
        let inner = if nests { nesting + 1 } else { nesting };
        work.extend(node.children().map(|c| (c, inner)));
    }
    total
}

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let mut found = Vec::new();
    for (function, name, at) in functions(cx) {
        if function.kind() == ARROW_FN {
            continue;
        }
        let s = score(function);
        if i64::try_from(s).unwrap_or(i64::MAX) > max {
            found.push((at, name, s));
        }
    }
    for (at, name, s) in found {
        cx.report(at, format!("{name} scores {s} for how hard it is to follow, more than {max}"))
            .note("move nested parts into functions of their own, and return early")
            .emit();
    }
}

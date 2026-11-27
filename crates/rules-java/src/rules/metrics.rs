//! The measures that the rules on the size and complexity of code share, with their
//! definitions.
//!
//! Code that belongs to a class declared inside a method, an anonymous class included, is
//! measured with that class and not with the method around it. Lambdas are part of the
//! method they are written in.

use tx0_java::kind::{
    AMP2, BINARY_EXPR, BLOCK, CATCH_CLAUSE, CLASS_BODY, COMPACT_CONSTRUCTOR_DECL, CONDITIONAL_EXPR,
    CONSTRUCTOR_DECL, DEFAULT_KW, DO_STMT, ENUM_BODY, FOR_STMT, FOREACH_STMT, GUARD, IF_STMT, LAMBDA_EXPR,
    METHOD_DECL, PIPE2, SWITCH_EXPR, SWITCH_LABEL, SWITCH_STMT, SYNCHRONIZED_STMT, TRY_STMT, WHILE_STMT,
};
use tx0_rule::Context;
use tx0_syntax::{SyntaxKind, SyntaxNode};

/// Methods, constructors and compact constructors with a body, in text order.
pub(crate) fn methods<'a>(cx: &Context<'a>) -> Vec<SyntaxNode<'a>> {
    let mut out: Vec<SyntaxNode<'a>> = [METHOD_DECL, CONSTRUCTOR_DECL, COMPACT_CONSTRUCTOR_DECL]
        .into_iter()
        .flat_map(|kind| cx.nodes_of(kind))
        .filter(|m| m.child(BLOCK).is_some())
        .collect();
    out.sort_by_key(|m| m.id());
    out
}

/// Calls `visit` for every node below `node` that belongs to the same code, in preorder:
/// class bodies are not entered. The walk keeps its own stack, since expressions such as long
/// concatenations nest deeper than the call stack allows.
pub(crate) fn walk<'a>(node: SyntaxNode<'a>, visit: &mut impl FnMut(SyntaxNode<'a>)) {
    let mut stack: Vec<SyntaxNode<'a>> = node.children().collect();
    stack.reverse();
    while let Some(next) = stack.pop() {
        if next.kind() == CLASS_BODY || next.kind() == ENUM_BODY {
            continue;
        }
        visit(next);
        let at = stack.len();
        stack.extend(next.children());
        stack[at..].reverse();
    }
}

/// Whether a binary expression is `&&` or `||`, and which.
pub(crate) fn logical(expr: SyntaxNode<'_>) -> Option<SyntaxKind> {
    if expr.kind() != BINARY_EXPR {
        return None;
    }
    expr.child_tokens().map(tx0_syntax::SyntaxToken::kind).find(|k| *k == AMP2 || *k == PIPE2)
}

/// The cyclomatic complexity of a method: one, plus one for each point where the path
/// through it can branch. Those are `if` statements, loops, `catch` clauses, conditional
/// expressions, `case` labels other than `default`, guards of patterns, and the operators
/// `&&` and `||`.
pub(crate) fn cyclomatic(method: SyntaxNode<'_>) -> usize {
    let mut count = 1;
    walk(method, &mut |node| {
        let kind = node.kind();
        let branches =
            [IF_STMT, FOR_STMT, FOREACH_STMT, WHILE_STMT, DO_STMT, CATCH_CLAUSE, CONDITIONAL_EXPR, GUARD]
                .contains(&kind)
                || (kind == SWITCH_LABEL
                    && node.child_token(DEFAULT_KW).is_none()
                    && node.first_child().is_some())
                || logical(node).is_some();
        if branches {
            count += 1;
        }
    });
    count
}

/// The nesting-weighted complexity of a method, tx0's measure of how hard it is to follow:
///
/// - each `if`, conditional expression, `switch`, loop and `catch` clause adds one, plus
///   one for every structure of these kinds and every lambda it is nested in;
/// - each `else`, including the `else` of an `else if`, adds one;
/// - each run of the same logical operator adds one, so `a && b && c` adds one and
///   `a && b || c` adds two;
/// - each `break` or `continue` to a label adds one.
///
/// An `if` that directly follows `else` is counted as part of its chain, without nesting.
pub(crate) fn weighted(method: SyntaxNode<'_>) -> usize {
    let mut total = 0;
    // Nodes to weigh, with their nesting depth and whether they are an `if` after `else`.
    let mut stack: Vec<(SyntaxNode<'_>, usize, bool)> =
        method.child(BLOCK).into_iter().map(|b| (b, 0, false)).collect();
    while let Some((node, depth, chained)) = stack.pop() {
        let kind = node.kind();
        if kind == CLASS_BODY || kind == ENUM_BODY {
            continue;
        }
        if kind == IF_STMT {
            total += if chained { 1 } else { 1 + depth };
            let mut parts = node.children();
            if let Some(condition) = parts.next() {
                stack.push((condition, depth, false));
            }
            if let Some(then) = parts.next() {
                stack.push((then, depth + 1, false));
            }
            if let Some(otherwise) = parts.next() {
                if otherwise.kind() == IF_STMT {
                    stack.push((otherwise, depth, true));
                } else {
                    total += 1;
                    stack.push((otherwise, depth + 1, false));
                }
            }
            continue;
        }
        let nests = [
            FOR_STMT,
            FOREACH_STMT,
            WHILE_STMT,
            DO_STMT,
            SWITCH_STMT,
            SWITCH_EXPR,
            CATCH_CLAUSE,
            CONDITIONAL_EXPR,
        ]
        .contains(&kind);
        let inner = if nests {
            total += 1 + depth;
            depth + 1
        } else if kind == LAMBDA_EXPR {
            depth + 1
        } else {
            if let Some(op) = logical(node) {
                let parent = node.parent().map(unparen_parent);
                if parent.and_then(logical) != Some(op) {
                    total += 1;
                }
            }
            let jump = kind == tx0_java::kind::BREAK_STMT || kind == tx0_java::kind::CONTINUE_STMT;
            if jump && node.child_tokens().any(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())) {
                total += 1;
            }
            depth
        };
        stack.extend(node.children().map(|c| (c, inner, false)));
    }
    total
}

/// The node a value goes to, past the parentheses around it.
fn unparen_parent(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut node = node;
    while node.kind() == tx0_java::kind::PAREN_EXPR {
        match node.parent() {
            Some(p) => node = p,
            None => break,
        }
    }
    node
}

/// The control structures that make code nest, for the nesting depth.
pub(crate) const NESTING: [SyntaxKind; 9] = [
    IF_STMT,
    FOR_STMT,
    FOREACH_STMT,
    WHILE_STMT,
    DO_STMT,
    SWITCH_STMT,
    TRY_STMT,
    SYNCHRONIZED_STMT,
    SWITCH_EXPR,
];

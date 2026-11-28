//! The measures that the rules on the size and complexity of code share, with their
//! definitions.
//!
//! Code that belongs to a class declared inside a method, an anonymous class included, is
//! measured with that class and not with the method around it. Lambdas are part of the
//! method they are written in.

use tx0_java::kind::{
    AMP2, BINARY_EXPR, BLOCK, CATCH_CLAUSE, CLASS_BODY, COMPACT_CONSTRUCTOR_DECL, CONDITIONAL_EXPR,
    CONSTRUCTOR_DECL, DEFAULT_KW, DO_STMT, ENUM_BODY, FOR_STMT, FOREACH_STMT, GUARD, IF_STMT, LAMBDA_EXPR,
    METHOD_DECL, PIPE2, RETURN_STMT, SWITCH_EXPR, SWITCH_LABEL, SWITCH_STMT, SYNCHRONIZED_STMT, TRY_STMT,
    WHILE_STMT,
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

/// Whether a binary expression is `&&` or `||`, and which.
pub(crate) fn logical(expr: SyntaxNode<'_>) -> Option<SyntaxKind> {
    if expr.kind() != BINARY_EXPR {
        return None;
    }
    expr.child_tokens().map(tx0_syntax::SyntaxToken::kind).find(|k| *k == AMP2 || *k == PIPE2)
}

/// The measures of one method, taken in one walk over its body.
///
/// The cyclomatic complexity is one, plus one for each point where the path through the
/// method can branch. Those are `if` statements, loops, `catch` clauses, conditional
/// expressions, `case` labels other than `default`, guards of patterns, and the operators
/// `&&` and `||`.
///
/// The nesting-weighted complexity, tx0's measure of how hard a method is to follow:
///
/// - each `if`, conditional expression, `switch`, loop and `catch` clause adds one, plus
///   one for every structure of these kinds and every lambda it is nested in;
/// - each `else`, including the `else` of an `else if`, adds one;
/// - each run of the same logical operator adds one, so `a && b && c` adds one and
///   `a && b || c` adds two;
/// - each `break` or `continue` to a label adds one.
///
/// An `if` that directly follows `else` is counted as part of its chain, without nesting.
///
/// The returns are the `return` statements of the method itself, not of its lambdas.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Measures {
    pub(crate) cyclomatic: usize,
    pub(crate) weighted: usize,
    pub(crate) returns: usize,
}

/// The measures of the methods of a file, in text order, and the control statements of
/// [`NESTING`] in them with the depth they are nested at, counting themselves. Built once
/// per file for the rules that ask.
pub(crate) struct FileMeasures {
    pub(crate) methods: Vec<(tx0_syntax::NodeId, Measures)>,
    pub(crate) nested: Vec<(tx0_syntax::NodeId, usize)>,
}

impl FileMeasures {
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(|_| {
            let mut nested = Vec::new();
            let methods = methods(cx).into_iter().map(|m| (m.id(), measure(m, &mut nested))).collect();
            Self { methods, nested }
        })
    }
}

/// One entry of the walk in [`measure`].
struct Step<'a> {
    node: SyntaxNode<'a>,
    /// The depth for the nesting-weighted complexity.
    depth: usize,
    /// Whether the node is an `if` right after `else`.
    chained: bool,
    /// The depth of control statements around the node.
    nesting: usize,
    in_lambda: bool,
}

/// Measures a method, adding its nested control statements to `nested`.
fn measure<'a>(method: SyntaxNode<'a>, nested: &mut Vec<(tx0_syntax::NodeId, usize)>) -> Measures {
    let mut out = Measures { cyclomatic: 1, weighted: 0, returns: 0 };
    let mut stack: Vec<Step<'a>> = method
        .child(BLOCK)
        .into_iter()
        .map(|node| Step { node, depth: 0, chained: false, nesting: 0, in_lambda: false })
        .collect();
    while let Some(Step { node, depth, chained, nesting, in_lambda }) = stack.pop() {
        let kind = node.kind();
        if kind == CLASS_BODY || kind == ENUM_BODY {
            continue;
        }
        let op = logical(node);
        let branches =
            [IF_STMT, FOR_STMT, FOREACH_STMT, WHILE_STMT, DO_STMT, CATCH_CLAUSE, CONDITIONAL_EXPR, GUARD]
                .contains(&kind)
                || (kind == SWITCH_LABEL
                    && node.child_token(DEFAULT_KW).is_none()
                    && node.first_child().is_some())
                || op.is_some();
        if branches {
            out.cyclomatic += 1;
        }
        if kind == RETURN_STMT && !in_lambda {
            out.returns += 1;
        }
        let inner_nesting = if NESTING.contains(&kind) && !chained { nesting + 1 } else { nesting };
        if inner_nesting > nesting {
            nested.push((node.id(), inner_nesting));
        }
        let in_lambda = in_lambda || kind == LAMBDA_EXPR;
        let step = |node, depth, chained| Step { node, depth, chained, nesting: inner_nesting, in_lambda };
        if kind == IF_STMT {
            out.weighted += if chained { 1 } else { 1 + depth };
            let mut parts = node.children();
            if let Some(condition) = parts.next() {
                stack.push(step(condition, depth, false));
            }
            if let Some(then) = parts.next() {
                stack.push(step(then, depth + 1, false));
            }
            if let Some(otherwise) = parts.next() {
                if otherwise.kind() == IF_STMT {
                    stack.push(step(otherwise, depth, true));
                } else {
                    out.weighted += 1;
                    stack.push(step(otherwise, depth + 1, false));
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
            out.weighted += 1 + depth;
            depth + 1
        } else if kind == LAMBDA_EXPR {
            depth + 1
        } else {
            if let Some(op) = op {
                let parent = node.parent().map(unparen_parent);
                if parent.and_then(logical) != Some(op) {
                    out.weighted += 1;
                }
            }
            let jump = kind == tx0_java::kind::BREAK_STMT || kind == tx0_java::kind::CONTINUE_STMT;
            if jump && node.child_tokens().any(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())) {
                out.weighted += 1;
            }
            depth
        };
        stack.extend(node.children().map(|c| step(c, inner, false)));
    }
    out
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

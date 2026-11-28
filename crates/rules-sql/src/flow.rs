//! The shape of procedural code: loops, jumps, handlers and the routine around a node.

use tx0_sql::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxNode};

use crate::syntax::{ROUTINES, call_name};

/// Loops of every dialect.
pub(crate) const LOOPS: [SyntaxKind; 4] = [LOOP_STMT, WHILE_STMT, FOR_STMT, REPEAT_STMT];

/// The routine, trigger or top-level block a node belongs to.
pub(crate) fn routine_of(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| {
        ROUTINES.contains(&a.kind())
            || a.kind() == BLOCK && a.parent().is_some_and(|p| p.kind() == SOURCE_FILE)
    })
}

/// Whether a node is inside a loop, without a routine boundary in between.
pub(crate) fn in_loop(node: SyntaxNode<'_>) -> bool {
    for ancestor in node.ancestors() {
        if LOOPS.contains(&ancestor.kind()) {
            return true;
        }
        if ROUTINES.contains(&ancestor.kind()) {
            return false;
        }
    }
    false
}

/// The nodes of a subtree, without descending into nested routines.
pub(crate) fn own_nodes(root: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    let mut stack: Vec<SyntaxNode<'_>> = root.children().collect();
    while let Some(node) = stack.pop() {
        if ROUTINES.contains(&node.kind()) {
            continue;
        }
        out.push(node);
        stack.extend(node.children());
    }
    out
}

/// Whether a statement always leaves the list it is in: `RETURN`, `RAISE`, `THROW`, `GOTO`,
/// an unconditional `EXIT`, `CONTINUE`, `LEAVE`, `ITERATE` or `BREAK`.
pub(crate) fn jumps(statement: SyntaxNode<'_>) -> bool {
    match statement.kind() {
        // PL/pgSQL's `RETURN NEXT` and `RETURN QUERY` add rows and go on.
        k if k == RETURN_STMT => !statement.tokens().nth(1).is_some_and(|t| {
            t.text().eq_ignore_ascii_case(b"next") || t.text().eq_ignore_ascii_case(b"query")
        }),
        k if k == THROW_STMT || k == GOTO_STMT || k == BREAK_STMT => true,
        k if k == RAISE_STMT => raises(statement),
        k if k == EXIT_STMT || k == CONTINUE_STMT => statement.child_token(WHEN_KW).is_none(),
        k if k == CALL_STMT => statement
            .first_child()
            .filter(|c| c.kind() == CALL_EXPR)
            .and_then(call_name)
            .is_some_and(|n| n == "raise_application_error"),
        _ => false,
    }
}

/// Whether a `RAISE` statement raises an error: PL/SQL's `RAISE` always does, PL/pgSQL's
/// only at the level `EXCEPTION` (the default), and T-SQL's `RAISERROR` and MySQL's
/// `SIGNAL` are left alone.
fn raises(statement: SyntaxNode<'_>) -> bool {
    let first = statement.first_token();
    if first.is_none_or(|t| t.kind() != RAISE_KW) {
        return false;
    }
    let level = statement.child_tokens().nth(1);
    level.is_none_or(|t| {
        !["debug", "log", "info", "notice", "warning"]
            .iter()
            .any(|w| t.text().eq_ignore_ascii_case(w.as_bytes()))
    })
}

/// Whether code holds a statement that leaves a loop or routine: an `EXIT`, `LEAVE`,
/// `BREAK`, `RETURN`, `GOTO`, a raised error, or a `THROW`.
pub(crate) fn has_exit(body: SyntaxNode<'_>) -> bool {
    own_nodes(body).into_iter().any(|n| {
        matches!(n.kind(), k if k == EXIT_STMT || k == RETURN_STMT || k == BREAK_STMT || k == GOTO_STMT || k == THROW_STMT)
            || n.kind() == RAISE_STMT
            || n.kind() == CALL_EXPR && call_name(n).is_some_and(|c| c == "raise_application_error" || c == "raiserror")
    })
}

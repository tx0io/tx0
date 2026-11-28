//! What the rules about loops share.

use tx0_php::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::{FUNCTIONS, int_value};

/// The kinds of loop statements.
pub(crate) const LOOPS: [tx0_syntax::SyntaxKind; 4] = [WHILE_STMT, DO_STMT, FOR_STMT, FOREACH_STMT];

/// Whether `node` is inside a loop of the function it belongs to.
pub(crate) fn in_loop(node: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| !FUNCTIONS.contains(&a.kind()) && !crate::syntax::CLASSES.contains(&a.kind()))
        .any(|a| LOOPS.contains(&a.kind()))
}

/// The body of a loop statement.
pub(crate) fn body(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match stmt.kind() {
        DO_STMT => stmt.first_child(),
        _ => stmt.children().filter(|c| !matches!(c.kind(), FOR_INIT | FOR_COND | FOR_UPDATE)).last(),
    }
}

/// Whether something in `body` leaves the loop `stmt`: a `break` or `continue` that
/// targets it or a loop around it, `return`, `throw`, `exit`, `goto` or `yield`.
/// Functions and classes declared inside do not count.
pub(crate) fn leaves(stmt: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    let mut work = vec![body];
    while let Some(node) = work.pop() {
        match node.kind() {
            k if FUNCTIONS.contains(&k) || crate::syntax::CLASSES.contains(&k) => continue,
            RETURN_STMT | GOTO_STMT | THROW_EXPR | EXIT_EXPR | YIELD_EXPR | YIELD_FROM_EXPR => return true,
            BREAK_STMT => {
                let levels = node.first_child().and_then(int_value).unwrap_or(1);
                let inner = node
                    .ancestors()
                    .take_while(|a| *a != stmt)
                    .filter(|a| LOOPS.contains(&a.kind()) || a.kind() == SWITCH_STMT)
                    .count();
                if i64::try_from(inner).unwrap_or(i64::MAX) < levels {
                    return true;
                }
            }
            EXPR_STMT
                if node.first_child().and_then(crate::syntax::Call::of).is_some_and(|c| {
                    matches!(
                        c.name(),
                        "wp_die" | "wp_send_json" | "wp_send_json_success" | "wp_send_json_error"
                    )
                }) =>
            {
                return true;
            }
            _ => {}
        }
        work.extend(node.children());
    }
    false
}

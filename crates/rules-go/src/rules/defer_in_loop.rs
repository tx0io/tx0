use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BLOCK, BREAK_STMT, CALL_EXPR, CASE_CLAUSE, COMM_CLAUSE, CONTINUE_STMT, DEFER_STMT, ELSE_KW, EXPR_STMT,
    FOR_STMT, FUNC_DECL, FUNC_LIT, GOTO_STMT, IDENT, IF_STMT, LABELED_STMT, NAME, RETURN_STMT, SELECT_STMT,
    SWITCH_STMT, TYPE_SWITCH_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// A `defer` inside the body of a `for` loop runs when the function returns, not at the
/// end of the iteration, so resources pile up until the loop is done: open files, held
/// locks, pending calls.
///
/// A `defer` in a function literal inside the loop runs when that literal returns and is
/// fine. So is a `defer` after which the iteration always leaves the loop, by `return` or
/// `break`, since it runs at most once. One that runs once for another reason, such as a
/// guard for lazy initialization, is still reported, and some loops defer on purpose,
/// such as one that takes a lock for each element and holds all of them, so the rule is
/// recommended rather than on by default.
pub(crate) struct DeferInLoop(RuleInfo);

impl DeferInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "defer-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance", "resources"],
            "a `defer` inside a loop runs only when the function returns",
        ))
    }
}

impl Default for DeferInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeferInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFER_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(DEFER_STMT) {
            let Some(enclosing) =
                stmt.ancestors().find(|n| [FOR_STMT, FUNC_LIT, FUNC_DECL].contains(&n.kind()))
            else {
                continue;
            };
            if enclosing.kind() == FOR_STMT && !leaves_loop_after(stmt, enclosing) {
                cx.report(stmt, "this `defer` runs when the function returns, not after each iteration")
                    .note("move the loop body into a function, or release the resource without `defer`")
                    .emit();
            }
        }
    }
}

/// Whether the iteration that runs the `defer` always leaves the loop afterwards, so that
/// the `defer` runs at most once: whether, in its own list of statements or in one around
/// it inside the loop, a later statement leaves the loop and no statement before that one
/// may go on to the next iteration.
fn leaves_loop_after(defer: SyntaxNode<'_>, lp: SyntaxNode<'_>) -> bool {
    let mut stmt = defer;
    while let Some(parent) = stmt.parent().filter(|p| *p != lp) {
        if [BLOCK, CASE_CLAUSE, COMM_CLAUSE].contains(&parent.kind()) {
            for next in std::iter::successors(stmt.next_sibling(), |s| s.next_sibling()) {
                if leaves(next, lp) {
                    return true;
                }
                if may_continue(next, lp) {
                    return false;
                }
            }
        }
        stmt = parent;
    }
    false
}

/// Whether a statement contains a `continue` of the loop `lp` or a `goto`, either of which
/// may start another iteration.
fn may_continue(stmt: SyntaxNode<'_>, lp: SyntaxNode<'_>) -> bool {
    stmt.descendants().any(|n| match n.kind() {
        k if k == GOTO_STMT => true,
        k if k == CONTINUE_STMT => {
            n.child_token(IDENT).is_some() || n.ancestors().find(|a| a.kind() == FOR_STMT) == Some(lp)
        }
        _ => false,
    })
}

/// Whether a statement always leaves the loop `lp`: by `return`, `goto` or `panic(...)`,
/// by a `break` that ends the loop, or by a block or an `if` and `else` all of whose
/// branches do.
fn leaves(stmt: SyntaxNode<'_>, lp: SyntaxNode<'_>) -> bool {
    match stmt.kind() {
        k if k == RETURN_STMT || k == GOTO_STMT => true,
        k if k == BREAK_STMT => breaks(stmt, lp),
        k if k == EXPR_STMT => is_panic(stmt),
        k if k == BLOCK || k == LABELED_STMT => stmt.children().any(|s| leaves(s, lp)),
        k if k == IF_STMT => {
            // An `else if` chain is followed without recursion, as it can be long.
            let mut branch = stmt;
            loop {
                let then = branch.child(BLOCK).is_some_and(|b| leaves(b, lp));
                let otherwise = branch.child_token(ELSE_KW).and_then(|_| branch.children().last());
                match otherwise {
                    Some(next) if then && next.kind() == IF_STMT => branch = next,
                    Some(last) => return then && leaves(last, lp),
                    None => return false,
                }
            }
        }
        _ => false,
    }
}

/// Whether a `break` ends the loop `lp` or one around it.
fn breaks(stmt: SyntaxNode<'_>, lp: SyntaxNode<'_>) -> bool {
    // A labeled break ends the statement it names. Labels are unique within a function, so
    // a statement around the loop with that label is the one.
    if let Some(label) = stmt.child_token(IDENT) {
        return lp.ancestors().any(|n| {
            n.kind() == LABELED_STMT && n.child_token(IDENT).is_some_and(|l| l.text() == label.text())
        });
    }
    // A plain break ends the innermost loop, switch or select.
    let breakable = [FOR_STMT, SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT];
    stmt.ancestors().find(|n| breakable.contains(&n.kind())) == Some(lp)
}

fn is_panic(stmt: SyntaxNode<'_>) -> bool {
    stmt.first_child().is_some_and(|call| {
        call.kind() == CALL_EXPR
            && call.first_child().is_some_and(|f| f.kind() == NAME && f.text() == b"panic")
    })
}

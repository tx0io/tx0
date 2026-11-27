use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    AWAIT_EXPR, BREAK_STMT, DO_STMT, FOR_STMT, RETURN_STMT, THROW_STMT, WHILE_STMT, YIELD_EXPR,
};

use super::info;
use crate::syntax::{Constant, FUNCTIONS, LOOPS, constant, never_returns, recovered, token_span};

/// `while (true) { poll(); }` with no way out: a loop whose condition is always true and
/// whose body has no `break`, `return` or `throw`, and calls no function named for not
/// returning, never ends and blocks the thread. In a generator or async function, `yield`
/// and `await` hand control back, so such loops are left alone there.
///
/// Reported are `while (true)`, `do ... while (true)` and `for (;;)` loops, also with `1`
/// as the condition.
pub(crate) struct EndlessLoop(RuleInfo);

impl EndlessLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "endless-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop with an always-true condition has no `break`, `return` or `throw`",
        ))
    }
}

impl Default for EndlessLoop {
    fn default() -> Self {
        Self::new()
    }
}

fn always_true(condition: Option<SyntaxNode<'_>>) -> bool {
    match condition.and_then(constant) {
        Some(Constant::Bool(true)) => true,
        Some(Constant::Number(n)) => n != 0.0,
        _ => false,
    }
}

/// The condition of a `for` statement, if it has one.
fn for_condition(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut semicolons = 0;
    for element in stmt.elements() {
        match element {
            tx0_syntax::Element::Token(t) if t.kind() == tx0_ts::kind::SEMICOLON => semicolons += 1,
            tx0_syntax::Element::Node(n) if semicolons == 1 => return Some(n),
            _ => {}
        }
    }
    None
}

impl Rule for EndlessLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [WHILE_STMT, DO_STMT, FOR_STMT] {
            for stmt in cx.nodes_of(kind) {
                let endless = match kind {
                    k if k == WHILE_STMT => always_true(stmt.first_child()),
                    k if k == DO_STMT => always_true(stmt.children().nth(1)),
                    _ => {
                        let semicolons =
                            stmt.child_tokens().filter(|t| t.kind() == tx0_ts::kind::SEMICOLON).count();
                        semicolons == 2 && (for_condition(stmt).is_none() || always_true(for_condition(stmt)))
                    }
                };
                if !endless || exits(stmt) || recovered(stmt) {
                    continue;
                }
                let Some(keyword) = stmt.first_token() else { continue };
                cx.report_span(
                    token_span(keyword),
                    crate::symbol(stmt),
                    "this loop never ends: nothing leaves it",
                )
                .emit();
            }
        }
    }
}

/// Whether something in a loop can leave it or hand control back.
fn exits(stmt: SyntaxNode<'_>) -> bool {
    stmt.descendants().any(|n| {
        let nested = n.ancestors().take_while(|a| *a != stmt).any(|a| FUNCTIONS.contains(&a.kind()));
        if nested {
            return false;
        }
        match n.kind() {
            k if k == RETURN_STMT || k == THROW_STMT || k == YIELD_EXPR || k == AWAIT_EXPR => true,
            k if k == BREAK_STMT => {
                n.first_child().is_some()
                    || !n
                        .ancestors()
                        .take_while(|a| *a != stmt)
                        .any(|a| LOOPS.contains(&a.kind()) || a.kind() == tx0_ts::kind::SWITCH_STMT)
            }
            _ => never_returns(n),
        }
    })
}

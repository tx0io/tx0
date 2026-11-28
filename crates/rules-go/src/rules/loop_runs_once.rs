use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BLOCK, BREAK_STMT, CONTINUE_STMT, EXPR_STMT, FOR_STMT, GOTO_STMT, IDENT, RANGE_CLAUSE, RETURN_STMT,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{is_builtin_call, statement_call, statements};

/// `for i := 0; i < n; i++ { ...; return x }`: the body ends in a `return`, `break` or
/// `panic` on every path through it, and nothing in it continues the loop, so the loop
/// runs at most once. Usually the exit belonged inside an `if`, or after the loop.
///
/// The loop must have a condition or a post statement, and its body must end in a
/// `return`, an unlabeled `break` or a call of the builtin `panic`, with no `continue` and
/// no `goto` anywhere in the body, and the body must have at least one statement before
/// the exit: `for scanner.Scan() { break }` waits for one line on purpose. Loops over `range` are left alone, since taking the
/// first element of a map or channel that way is common.
pub(crate) struct LoopRunsOnce(RuleInfo);

impl LoopRunsOnce {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-runs-once",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a counting or conditional loop always leaves at the end of its first iteration",
        ))
    }
}

impl Default for LoopRunsOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopRunsOnce {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for for_stmt in cx.nodes_of(FOR_STMT) {
            if for_stmt.child(RANGE_CLAUSE).is_some() {
                continue;
            }
            let has_clause = for_stmt.children().any(|c| c.kind() != BLOCK);
            let Some(body) = for_stmt.child(BLOCK) else { continue };
            let stmts = statements(body);
            // A body that is only the exit waits for one iteration on purpose.
            let [_, .., last] = stmts.as_slice() else { continue };
            let last = *last;
            let exits = last.kind() == RETURN_STMT
                || (last.kind() == BREAK_STMT && last.child_token(IDENT).is_none())
                || (last.kind() == EXPR_STMT
                    && statement_call(last).is_some_and(|c| is_builtin_call(&scopes, c, "panic")));
            let continues = body.descendants().any(|n| n.kind() == CONTINUE_STMT || n.kind() == GOTO_STMT);
            if !has_clause || !exits || continues {
                continue;
            }
            cx.report(last, "the loop always leaves here, so it runs at most once")
                .label(for_stmt, "this loop")
                .emit();
        }
    }
}

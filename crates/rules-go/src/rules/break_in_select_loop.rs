use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BREAK_STMT, COMM_CLAUSE, FOR_STMT, FUNC_LIT, IDENT, SELECT_STMT, SWITCH_STMT, TYPE_SWITCH_STMT,
};
use tx0_rule::{Context, Rule};

use super::info;

/// ```go
/// for {
///     select {
///     case <-done:
///         break
///     case v := <-in:
///         handle(v)
///     }
/// }
/// ```
/// A `break` without a label leaves the innermost `for`, `switch` or `select`, which here
/// is the `select`, so the loop goes on and the goroutine never stops. A label on the loop,
/// `break loop`, or a `return` leaves it.
///
/// Reported is a `break` without a label that is a statement of a case of a `select`
/// inside a `for` loop of the same function. A `break` nested in an `if` of the case,
/// which skips the rest of the case, is left alone.
pub(crate) struct BreakInSelectLoop(RuleInfo);

impl BreakInSelectLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "break-in-select-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `break` in a `select` inside a loop leaves only the `select`, not the loop",
        ))
    }
}

impl Default for BreakInSelectLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BreakInSelectLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("select") {
            return;
        }
        for stmt in cx.nodes_of(BREAK_STMT) {
            if stmt.child_token(IDENT).is_some() {
                continue;
            }
            let mut ancestors = stmt.ancestors().filter(|a| {
                [FOR_STMT, SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT, FUNC_LIT].contains(&a.kind())
            });
            let in_select = ancestors.next().is_some_and(|a| a.kind() == SELECT_STMT);
            // A `break` inside an `if` of the case skips the rest of the case on purpose.
            let in_case = stmt.parent().is_some_and(|p| p.kind() == COMM_CLAUSE);
            if in_select && in_case && ancestors.next().is_some_and(|a| a.kind() == FOR_STMT) {
                cx.report(stmt, "this `break` leaves the `select`; the loop around it goes on")
                    .note("break with a label on the loop, or return")
                    .emit();
            }
        }
    }
}

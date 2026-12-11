use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, COMM_CLAUSE, FOR_STMT, FUNC_LIT, SELECT_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// ```go
/// for {
///     select {
///     case msg := <-in:
///         handle(msg)
///     case <-time.After(time.Minute):
///         return
///     }
/// }
/// ```
/// `time.After` makes a new timer each time the `select` runs, so a busy loop makes one
/// timer per message, and before Go 1.23 each lived until it fired. The timeout also
/// restarts with every message. A `time.Timer` made once and reset, or a context with a
/// deadline, avoids both.
///
/// Reported is a call of `time.After` in a case of a `select` inside a `for` loop of the
/// same function, in a module whose `go.mod` says a Go before 1.23 or no version. From Go
/// 1.23 on, a timer nothing refers to is collected before it fires.
pub(crate) struct TimerPerIteration(RuleInfo);

impl TimerPerIteration {
    pub(crate) fn new() -> Self {
        Self(info(
            "timer-per-iteration",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`time.After` in a `select` inside a loop makes a new timer on every iteration",
        ))
    }
}

impl Default for TimerPerIteration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TimerPerIteration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::at_least(cx, 23) || !scope::imports(cx.tree(), b"time") || !cx.text_has("After(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"time", b"After")) {
                continue;
            }
            let received = call.parent().is_some_and(|p| {
                p.kind() == tx0_go::kind::UNARY_EXPR && p.child_token(tx0_go::kind::ARROW).is_some()
            });
            let clause = call.ancestors().find(|a| a.kind() == COMM_CLAUSE);
            let colon = clause.and_then(|c| c.child_token(tx0_go::kind::COLON)).map(|c| c.text_range().start);
            let in_case = received && colon.is_some_and(|at| call.text_range().end <= at);
            if !in_case {
                continue;
            }
            let looped = call
                .ancestors()
                .take_while(|a| a.kind() != FUNC_LIT && a.kind() != tx0_go::kind::FUNC_DECL)
                .skip_while(|a| a.kind() != SELECT_STMT)
                .any(|a| a.kind() == FOR_STMT);
            if looped {
                cx.report(call, "a new timer is made every time the loop runs the `select`")
                    .note("make a `time.Timer` once and reset it, or use a context with a deadline")
                    .emit();
            }
        }
    }
}

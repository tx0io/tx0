use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, COMM_CLAUSE, DEFAULT_KW, FOR_CLAUSE, FOR_STMT, RANGE_CLAUSE, SELECT_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{after_comment, may_vary, statements};

/// `for !done {}` or `for { select { case <-ch: ...; default: } }`: the loop checks again
/// and again without ever blocking, so it keeps a processor busy while it waits, and a
/// condition that another goroutine sets without synchronization may never be seen at
/// all. A channel receive, a `sync.WaitGroup` or a condition variable blocks until there is
/// something to do.
///
/// Reported are `for` loops without a range or post statement whose body is empty and has
/// no comment, unless the condition calls a function or receives, which can do the work
/// of the loop, as in `for processNext() {}`, and `for` loops whose body is only a `select` with an empty `default` case.
pub(crate) struct BusyWait(RuleInfo);

impl BusyWait {
    pub(crate) fn new() -> Self {
        Self(info(
            "busy-wait",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "performance"],
            "a loop spins on the processor while it waits, with an empty body or a `select` whose `default` does nothing",
        ))
    }
}

impl Default for BusyWait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BusyWait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for for_stmt in cx.nodes_of(FOR_STMT) {
            if for_stmt.child(RANGE_CLAUSE).is_some() {
                continue;
            }
            if for_stmt.child(FOR_CLAUSE).is_some_and(|c| crate::syntax::for_clause(c)[2].is_some()) {
                continue;
            }
            let Some(body) = for_stmt.child(BLOCK) else { continue };
            let stmts = statements(body);
            let closing = body.last_token().filter(|t| !after_comment(*t));
            // A condition that calls a function or receives may do the work itself.
            let condition_changes = for_stmt.children().any(|c| c.kind() != BLOCK && may_vary(c));
            if stmts.is_empty() && closing.is_some() && !condition_changes {
                cx.report(for_stmt, "this loop spins with an empty body while it waits").emit();
                continue;
            }
            let [select] = stmts.as_slice() else { continue };
            if select.kind() != SELECT_STMT {
                continue;
            }
            let empty_default = select.children().filter(|c| c.kind() == COMM_CLAUSE).find(|c| {
                c.first_token().is_some_and(|t| t.kind() == DEFAULT_KW) && statements(*c).is_empty()
            });
            if let Some(default) = empty_default {
                cx.report(default, "the empty `default` makes this loop spin while it waits")
                    .note("without `default`, the `select` blocks until one of its cases can go on")
                    .emit();
            }
        }
    }
}

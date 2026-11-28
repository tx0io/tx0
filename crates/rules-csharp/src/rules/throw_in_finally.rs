use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CATCH_CLAUSE, FINALLY_CLAUSE, THROW_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::BODIES;

/// When the `try` block throws and its `finally` block throws too, the first exception is
/// lost and only the second propagates, hiding the original failure. Throws inside a nested
/// `try` that catches, or inside a lambda, are left alone.
pub(crate) struct ThrowInFinally(RuleInfo);

impl ThrowInFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `finally` block throws, which replaces any exception already on its way",
        ))
    }
}

impl Default for ThrowInFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowInFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(FINALLY_CLAUSE) {
            for stmt in clause.descendants().filter(|n| n.kind() == THROW_STMT) {
                let inside = stmt.ancestors().take_while(|a| a.id() != clause.id()).any(|a| {
                    BODIES.contains(&a.kind())
                        || a.kind() == CATCH_CLAUSE
                        || a.kind() == TRY_STMT && a.child(CATCH_CLAUSE).is_some()
                });
                if !inside {
                    cx.report(stmt, "this `throw` in `finally` replaces any exception already thrown").emit();
                }
            }
        }
    }
}

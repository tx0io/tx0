use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CATCH_CLAUSE, DESTRUCTOR_DECL, THROW_EXPR, THROW_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::BODIES;

/// An exception that escapes a finalizer runs on the finalizer thread, where nothing catches
/// it: the runtime terminates the process. Finalizers should release resources and never
/// throw.
pub(crate) struct ThrowingFinalizer(RuleInfo);

impl ThrowingFinalizer {
    pub(crate) fn new() -> Self {
        Self(info(
            "throwing-finalizer",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a finalizer throws an exception, which ends the process",
        ))
    }
}

impl Default for ThrowingFinalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowingFinalizer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(DESTRUCTOR_DECL) {
            for stmt in decl.descendants().filter(|n| n.kind() == THROW_STMT || n.kind() == THROW_EXPR) {
                let guarded = stmt.ancestors().take_while(|a| a.id() != decl.id()).any(|a| {
                    a.kind() == TRY_STMT && a.child(CATCH_CLAUSE).is_some() || BODIES.contains(&a.kind())
                });
                if !guarded {
                    cx.report(stmt, "an exception thrown from a finalizer ends the process").emit();
                }
            }
        }
    }
}

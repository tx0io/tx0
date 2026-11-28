use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;

/// An exception thrown in `finally` replaces one thrown in the `try`, which is then lost along
/// with its stack trace. Cleanup that may fail can catch its own failure, or add it with
/// `addSuppressed`.
pub(crate) struct ThrowInFinally(RuleInfo);

impl ThrowInFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `finally` block throws, which replaces an exception in flight",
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
            for node in clause.descendants().filter(|n| n.kind() == THROW_EXPR) {
                let caught = node.ancestors().take_while(|a| a.id() != clause.id()).any(|a| {
                    matches!(a.kind(), FUN_DECL | ANON_FUN | LAMBDA_EXPR | CLASS_BODY)
                        || a.kind() == BLOCK
                            && a.parent()
                                .is_some_and(|p| p.kind() == TRY_EXPR && p.child(CATCH_CLAUSE).is_some())
                });
                if caught {
                    continue;
                }
                cx.report(node, "a `throw` in `finally` replaces any exception thrown in the `try`").emit();
            }
        }
    }
}

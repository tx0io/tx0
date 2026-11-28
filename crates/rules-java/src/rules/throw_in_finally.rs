use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CATCH_CLAUSE, FINALLY_CLAUSE, THROW_STMT, TRY_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::is_body;

/// A `throw` in a `finally` block replaces whatever the `try` block threw: the original
/// exception, usually the more telling one, is lost. A failure of cleanup can be added to
/// it with `addSuppressed` instead.
///
/// A `throw` inside a `try` statement within the `finally` block that catches it is left
/// alone.
pub(crate) struct ThrowInFinally(RuleInfo);

impl ThrowInFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-in-finally",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an exception is thrown from a `finally` block, replacing any exception being thrown",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[THROW_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for throw in cx.nodes_of(THROW_STMT) {
            let Some(finally) = leaves_finally(throw) else { continue };
            cx.report(throw, "this exception replaces any exception the `try` block threw")
                .label(finally, "the `finally` block")
                .emit();
        }
    }
}

/// The `finally` clause a `throw` leaves, if no `try` statement in between catches.
fn leaves_finally(throw: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut child = throw;
    for ancestor in throw.ancestors() {
        if is_body(ancestor) {
            return None;
        }
        if ancestor.kind() == FINALLY_CLAUSE {
            return Some(ancestor);
        }
        if ancestor.kind() == TRY_STMT
            && ancestor.child(CATCH_CLAUSE).is_some()
            && ![CATCH_CLAUSE, FINALLY_CLAUSE].contains(&child.kind())
        {
            return None;
        }
        child = ancestor;
    }
    None
}

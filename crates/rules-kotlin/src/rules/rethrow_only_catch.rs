use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `catch (e: IOException) { throw e }` does what having no `catch` does. It is noise, or a
/// sign that handling was meant to be added. A rethrowing clause followed by a clause for a
/// wider type is left alone, since it keeps the exception from that clause.
pub(crate) struct RethrowOnlyCatch(RuleInfo);

impl RethrowOnlyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-that-only-rethrows",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `catch` block only throws the caught exception again",
        ))
    }
}

impl Default for RethrowOnlyCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RethrowOnlyCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM).and_then(|p| p.child(NAME)) else { continue };
            let Some(block) = clause.child(BLOCK) else { continue };
            let statements = statements(block);
            let [only] = statements.as_slice() else { continue };
            if only.kind() != THROW_EXPR {
                continue;
            }
            let Some(thrown) = only.first_child().map(unparen) else { continue };
            if thrown.kind() != NAME_REF || thrown.text() != param.text() {
                continue;
            }
            let later = clause.next_sibling().is_some_and(|n| n.kind() == CATCH_CLAUSE);
            if later {
                continue;
            }
            let Some(at) = clause.child(PARAM) else { continue };
            cx.report(at, "the `catch` only throws the exception again")
                .note("remove it, or handle the exception")
                .emit();
        }
    }
}

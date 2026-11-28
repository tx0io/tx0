use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, DESTRUCTOR_DECL, DIRECTIVE, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::name_text;

/// An object with a finalizer is kept alive for an extra garbage collection and finalized on
/// a separate thread, even when the finalizer does nothing. An empty finalizer only costs.
/// Finalizers that hold a conditional directive, which may compile to a non-empty body, are
/// left alone.
pub(crate) struct EmptyFinalizer(RuleInfo);

impl EmptyFinalizer {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-finalizer",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a finalizer has an empty body",
        ))
    }
}

impl Default for EmptyFinalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyFinalizer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(DESTRUCTOR_DECL) {
            let Some(block) = decl.child(BLOCK) else { continue };
            if block.children().next().is_some()
                || block.tokens().any(|t| t.leading_trivia().any(|p| p.kind() == DIRECTIVE))
            {
                continue;
            }
            let name = name_text(decl);
            cx.report(decl.child(NAME).unwrap_or(decl), format!("the finalizer of `{name}` is empty"))
                .note("remove it")
                .emit();
        }
    }
}

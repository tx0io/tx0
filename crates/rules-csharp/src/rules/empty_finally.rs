use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, FINALLY_CLAUSE};
use tx0_rule::{Context, Rule};

use crate::syntax::report_token;

use super::info;

/// An empty `finally` does nothing; it is usually what remains after cleanup code was moved,
/// or a placeholder for cleanup that was never written. A comment inside it says that it is
/// empty on purpose.
pub(crate) struct EmptyFinally(RuleInfo);

impl EmptyFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-finally",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `finally` block is empty",
        ))
    }
}

impl Default for EmptyFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["finally"]) {
            return;
        }
        for clause in cx.nodes_of(FINALLY_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.children().next().is_some() {
                continue;
            }
            let commented = block.tokens().skip(1).any(|t| {
                t.leading_trivia().any(|p| p.text().starts_with(b"//") || p.text().starts_with(b"/*"))
            });
            if commented {
                continue;
            }
            let Some(keyword) = clause.first_token() else { continue };
            report_token(cx, keyword, clause, "this `finally` block is empty").emit();
        }
    }
}

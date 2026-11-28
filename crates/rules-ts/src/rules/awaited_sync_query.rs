use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::AWAIT_EXPR;

use super::{info, testing};
use crate::syntax::unparen;

/// `getBy` and `queryBy` queries look once and return at once; `await` does not make them
/// wait. The test reads as if it waited for the element, which a `findBy` query does.
///
/// Reported are `await` expressions on `getBy`, `getAllBy`, `queryBy` and `queryAllBy`
/// calls.
pub(crate) struct AwaitedSyncQuery(RuleInfo);

impl AwaitedSyncQuery {
    pub(crate) fn new() -> Self {
        Self(info(
            "awaited-sync-query",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a synchronous `getBy` or `queryBy` query is awaited, as if it waited for the element",
        ))
    }
}

impl Default for AwaitedSyncQuery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwaitedSyncQuery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testing-library/") {
            return;
        }
        if !cx.text().contains("await") {
            return;
        }
        for expr in cx.nodes_of(AWAIT_EXPR) {
            let Some(inner) = expr.first_child().map(unparen).filter(|c| c.kind() == tx0_ts::kind::CALL_EXPR)
            else {
                continue;
            };
            if let Some(query) = testing::query(inner).filter(|q| !q.starts_with("find")) {
                cx.report(expr, format!("`{query}` returns at once; `await` does not make it wait")).emit();
            }
        }
    }
}

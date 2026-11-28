use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, testing};

/// `findBy` queries wait for an element and return a promise. A query whose promise is
/// neither awaited nor returned checks nothing: the test goes on before the element
/// appears and passes even if it never does.
///
/// Reported are statements that consist of a `findBy` or `findAllBy` call.
pub(crate) struct UnawaitedFindQuery(RuleInfo);

impl UnawaitedFindQuery {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-find-query",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the promise of a `findBy` query is dropped without `await`",
        ))
    }
}

impl Default for UnawaitedFindQuery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedFindQuery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testing-library/") {
            return;
        }
        if !cx.text().contains("find") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if testing::query(call).is_some_and(|q| q.starts_with("find")) && crate::syntax::discarded(call) {
                cx.report(call, "this query's promise is dropped, so the test does not wait for the element")
                    .emit();
            }
        }
    }
}

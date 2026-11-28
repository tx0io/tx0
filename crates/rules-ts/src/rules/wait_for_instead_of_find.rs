use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, CALL_EXPR, EXPR_STMT, RETURN_STMT};

use super::{info, testing};
use crate::syntax::{arguments, callee, unparen};

/// `findByText(...)` is `waitFor(() => getByText(...))` in one call, shorter and with a
/// clearer message on failure.
///
/// Reported are `waitFor` calls whose callback only calls a `getBy` or `getAllBy` query.
pub(crate) struct WaitForInsteadOfFind(RuleInfo);

impl WaitForInsteadOfFind {
    pub(crate) fn new() -> Self {
        Self(info(
            "wait-for-instead-of-find",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`waitFor` only retries a `getBy` query, which a `findBy` query does by itself",
        ))
    }
}

impl Default for WaitForInsteadOfFind {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WaitForInsteadOfFind {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testing-library/") {
            return;
        }
        if !cx.text().contains("waitFor") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee(call).is_none_or(|c| c.text() != b"waitFor") {
                continue;
            }
            let Some(callback) =
                arguments(call).first().map(|a| unparen(*a)).filter(|f| super::react::is_plain_function(*f))
            else {
                continue;
            };
            let body = match callback.child(BLOCK) {
                Some(block) => {
                    let statements: Vec<_> = block.children().collect();
                    match statements.as_slice() {
                        [s] if s.kind() == EXPR_STMT || s.kind() == RETURN_STMT => s.first_child(),
                        _ => None,
                    }
                }
                None => callback.children().last(),
            };
            let Some(inner) = body.map(unparen).filter(|b| b.kind() == CALL_EXPR) else { continue };
            if testing::query(inner).is_some_and(|q| q.starts_with("get")) {
                cx.report(call, "a `findBy` query waits for the element by itself").emit();
            }
        }
    }
}

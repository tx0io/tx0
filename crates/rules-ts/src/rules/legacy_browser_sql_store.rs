use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// Web SQL was never standardized and browsers have removed it, so `openDatabase` fails
/// on current ones. Its data was stored without the protections of later storage APIs, and
/// queries built from strings in it invite injection. `IndexedDB` replaces it.
///
/// Reported are calls of `openDatabase` and `window.openDatabase` with the four arguments
/// of Web SQL: name, version, description and size.
pub(crate) struct LegacyBrowserSqlStore(RuleInfo);

impl LegacyBrowserSqlStore {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-browser-sql-store",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "a Web SQL database is opened with `openDatabase`, an API that browsers have removed",
        ))
    }
}

impl Default for LegacyBrowserSqlStore {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyBrowserSqlStore {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("openDatabase") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if matches!(target.text(), b"openDatabase" | b"window.openDatabase")
                && crate::syntax::arguments(call).len() >= 4
            {
                cx.report(call, "Web SQL is removed from browsers; IndexedDB replaces it").emit();
            }
        }
    }
}

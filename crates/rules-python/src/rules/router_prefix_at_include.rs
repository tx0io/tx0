use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, keyword, method_call};

use super::info;

/// `app.include_router(users, prefix="/users")` puts part of every route's path far from the
/// routes. `APIRouter(prefix="/users")` keeps it with them, so the router reads the same
/// wherever it is included.
pub(crate) struct RouterPrefixAtInclude(RuleInfo);

impl RouterPrefixAtInclude {
    pub(crate) fn new() -> Self {
        Self(info(
            "router-prefix-at-include",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a FastAPI router gets its prefix where it is included, away from the routes that it applies to",
        ))
    }
}

impl Default for RouterPrefixAtInclude {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RouterPrefixAtInclude {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("prefix") || !imports_from(cx, "fastapi") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"include_router"))) {
                continue;
            }
            if let Some(prefix) = keyword(call, b"prefix") {
                let arg = prefix.parent().unwrap_or(prefix);
                cx.report(arg, "the prefix belongs to the `APIRouter(...)` that defines the routes").emit();
            }
        }
    }
}

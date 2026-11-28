use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::RETURN_STMT;
use tx0_rule::{Context, Rule};

use crate::api::{Keyword, keyword, keyword_constant};
use crate::defs::own_nodes;
use crate::web::{Framework, routes};

use super::info;

/// HTTP forbids a body in a `204 No Content` response. `FastAPI` still serializes what the
/// handler returns, which clients reject or which corrupts the next response on a kept-alive
/// connection. A handler with `status_code=204` returns nothing or `None`.
pub(crate) struct NoContentWithBody(RuleInfo);

impl NoContentWithBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "no-content-with-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a route declared with status 204 returns a value, though a 204 response has no body",
        ))
    }
}

impl Default for NoContentWithBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoContentWithBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("204") {
            return;
        }
        for route in routes(cx) {
            if route.framework != Framework::FastApi {
                continue;
            }
            let Some(status) = keyword(route.call, b"status_code") else { continue };
            if !(status.text() == b"204" || status.text().ends_with(b"HTTP_204_NO_CONTENT")) {
                continue;
            }
            for stmt in own_nodes(route.def).filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child() else { continue };
                if keyword_constant(value) != Some(Keyword::None) {
                    cx.report(value, "a route with status 204 must not return a body").emit();
                }
            }
        }
    }
}

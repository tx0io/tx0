use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, EXPR_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, imports_from, method_call};

use super::info;

/// Starlette and `FastAPI` wrap middleware in reverse order of `add_middleware`, so the one added
/// last runs first. When CORS is not the outermost layer, responses produced by other
/// middleware, such as authentication failures, lack the CORS headers and browsers hide them
/// from the page.
pub(crate) struct CorsMiddlewareNotLast(RuleInfo);

impl CorsMiddlewareNotLast {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-middleware-not-last",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`CORSMiddleware` is added before other middleware, so their error responses go out without CORS headers",
        ))
    }
}

impl Default for CorsMiddlewareNotLast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CorsMiddlewareNotLast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("CORSMiddleware")
            || !(imports_from(cx, "fastapi") || imports_from(cx, "starlette"))
        {
            return;
        }
        let mut cors: Option<(tx0_syntax::SyntaxNode<'_>, &[u8])> = None;
        let mut later = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, b"add_middleware")) = method_call(call) else { continue };
            if call.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            let first = Args::of(call).and_then(|a| a.positional.first().copied());
            if first.is_some_and(|f| f.text().ends_with(b"CORSMiddleware")) {
                cors = Some((call, receiver.text()));
                later = None;
            } else if let Some((_, app)) = cors
                && app == receiver.text()
            {
                later = later.or(Some(call));
            }
        }
        if let (Some((call, _)), Some(_)) = (cors, later) {
            cx.report(
                call,
                "middleware added after CORS runs outside it, and its responses lack CORS headers",
            )
            .emit();
        }
    }
}

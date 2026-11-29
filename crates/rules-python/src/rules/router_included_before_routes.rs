use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{EXPR_STMT, FUNCTION_DEF, MODULE};
use tx0_rule::{Context, Rule};

use crate::api::{Args, imports_from, method_call};
use crate::web::route_call;

use super::info;

/// `include_router` copies the routes a router has at that moment; routes declared on it or
/// routers included into it afterwards are not seen by the application. The router is filled
/// first and included last. Checked are statements at the top level of a module.
pub(crate) struct RouterIncludedBeforeRoutes(RuleInfo);

impl RouterIncludedBeforeRoutes {
    pub(crate) fn new() -> Self {
        Self(info(
            "router-included-before-routes",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a FastAPI router is included before routes or child routers are added to it, so those are never served",
        ))
    }
}

impl Default for RouterIncludedBeforeRoutes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RouterIncludedBeforeRoutes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("include_router") || !imports_from(cx, "fastapi") {
            return;
        }
        let Some(module) = cx.nodes_of(MODULE).next() else { return };
        let statements: Vec<_> = module.children().collect();
        let mut included: Vec<&[u8]> = Vec::new();
        for stmt in statements {
            if stmt.kind() == EXPR_STMT
                && let Some(call) = stmt.first_child()
                && let Some((receiver, b"include_router")) = method_call(call)
            {
                if included.contains(&receiver.text()) {
                    cx.report(
                        call,
                        "this router was already included, so what is added to it now is not served",
                    )
                    .emit();
                }
                if let Some(router) = Args::of(call).and_then(|a| a.positional.first().copied()) {
                    included.push(router.text());
                }
                continue;
            }
            if stmt.kind() == FUNCTION_DEF {
                for decorator in stmt.children().filter(|c| c.kind() == tx0_python::kind::DECORATOR) {
                    let Some((call, _)) = route_call(decorator) else { continue };
                    let Some(receiver) = call.first_child().and_then(tx0_syntax::SyntaxNode::first_child)
                    else {
                        continue;
                    };
                    if included.contains(&receiver.text()) {
                        cx.report(decorator, "this router was already included, so this route is not served")
                            .emit();
                    }
                }
            }
        }
    }
}

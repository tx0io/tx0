use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::DECORATOR;
use tx0_rule::{Context, Rule};

use crate::api::qualified;
use crate::scope::Scopes;
use crate::web::{frameworks, is_route};

use super::info;

/// Decorators apply from the bottom up, and `@app.route`, `@router.get` or Django's
/// `@receiver` register the function as it is at that point. A decorator written above them,
/// such as `@login_required`, wraps a function that the framework never calls, so its check
/// is skipped. Route and receiver decorators belong at the top; several of them stacked
/// together are fine.
pub(crate) struct RouteDecoratorNotOutermost(RuleInfo);

impl RouteDecoratorNotOutermost {
    pub(crate) fn new() -> Self {
        Self(info(
            "route-decorator-not-outermost",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a decorator is stacked above the one that registers the function as a route or signal receiver, so the registered function lacks it",
        ))
    }
}

impl Default for RouteDecoratorNotOutermost {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RouteDecoratorNotOutermost {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("route") && !text.contains("receiver") && !text.contains("fastapi") {
            return;
        }
        let frameworks = frameworks(cx);
        let mut scopes = None;
        for def in cx.nodes_of(tx0_python::kind::FUNCTION_DEF) {
            let decorators: Vec<_> = def.children().filter(|c| c.kind() == DECORATOR).collect();
            if decorators.len() < 2 {
                continue;
            }
            let mut registering = Vec::new();
            for decorator in &decorators {
                let route = is_route(*decorator, &frameworks);
                let receiver = !route
                    && decorator.text().windows(8).any(|w| w == b"receiver")
                    && decorator.first_child().and_then(tx0_syntax::SyntaxNode::first_child).is_some_and(
                        |callee| {
                            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                            qualified(scopes, callee).as_deref() == Some("django.dispatch.receiver")
                        },
                    );
                registering.push(route || receiver);
            }
            let Some(last) = registering.iter().rposition(|r| *r) else { continue };
            if let Some(above) = (0..last).find(|&i| !registering[i]) {
                cx.report(
                    decorators[above],
                    "this decorator sits above the registration, so the registered function lacks it",
                )
                .emit();
            }
        }
    }
}

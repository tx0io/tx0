use crate::syntax::{Call, calls_named, enclosing_body, name, uses_namespace};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Calling `services.BuildServiceProvider()` during registration builds a separate container
/// with its own singletons: a singleton resolved from it is a different instance from the one
/// the app uses later, and scoped services resolved from it are never disposed. Options
/// callbacks, factories that take an `IServiceProvider`, or `IConfigureOptions<T>` get services
/// from the app's container instead. The rule reports the call in files that use
/// `Microsoft.Extensions.DependencyInjection`, inside `ConfigureServices` or followed by
/// further registrations on the same collection; building the final provider is fine.
pub(crate) struct SecondServiceProvider(RuleInfo);

impl SecondServiceProvider {
    pub(crate) fn new() -> Self {
        Self(info(
            "second-service-provider",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`BuildServiceProvider` is called while services are still being registered, which creates a second container",
        ))
    }
}

impl Default for SecondServiceProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecondServiceProvider {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["BuildServiceProvider"]) {
            return;
        }
        if !uses_namespace(cx, "Microsoft.Extensions.DependencyInjection") {
            return;
        }
        for call in calls_named(cx, &["BuildServiceProvider"]) {
            let Some(receiver) = call.receiver else { continue };
            let Some(body) = enclosing_body(call.node) else { continue };
            let start = call.node.text_range().end;
            let registers_after = body.descendants().filter_map(Call::of).any(|c| {
                c.node.text_range().start >= start
                    && c.name.text().starts_with(b"Add")
                    && c.receiver.is_some_and(|r| r.text() == receiver.text())
            });
            let in_configure = name(body) == Some(b"ConfigureServices");
            if registers_after || in_configure {
                cx.report(call.node, "a second service container is built during registration").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::AWAIT_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, unparen, uses_namespace};

use super::info;

/// An `await` resumes on the synchronization context it started on, if there is one. Library
/// code that does not need that context can use `ConfigureAwait(false)` to resume on any
/// thread, which avoids deadlocks when a caller blocks on the task and saves a context switch.
/// Application code, ASP.NET Core and tests have no context to return to, so the rule is
/// in the `all` tier and skips files that use ASP.NET Core, xUnit, `NUnit` or `MSTest`.
pub(crate) struct AwaitWithoutConfigure(RuleInfo);

impl AwaitWithoutConfigure {
    pub(crate) fn new() -> Self {
        Self(info(
            "await-without-configure",
            Tier::All,
            Level::Warning,
            &["performance"],
            "a task is awaited in library code without `ConfigureAwait`, so the rest of the method resumes on the caller's context",
        ))
    }
}

impl Default for AwaitWithoutConfigure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwaitWithoutConfigure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["await"]) {
            return;
        }
        let skipped = [
            "Microsoft.AspNetCore",
            "Xunit",
            "NUnit",
            "Microsoft.VisualStudio.TestTools",
            "UnityEngine",
            "System.Windows",
            "Microsoft.Maui",
        ];
        if skipped.iter().any(|n| uses_namespace(cx, n)) {
            return;
        }
        for expr in cx.nodes_of(AWAIT_EXPR) {
            let Some(value) = expr.first_child().map(unparen) else { continue };
            if Call::of(value).is_some_and(|c| c.named("ConfigureAwait") || c.named("Yield")) {
                continue;
            }
            cx.report(expr, "this `await` resumes on the captured context")
                .note("add `.ConfigureAwait(false)` if the context is not needed")
                .emit();
        }
    }
}

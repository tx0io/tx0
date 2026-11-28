use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CONDITIONAL_EXPR, IF_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::calls_named;

use super::info;

/// `UseDeveloperExceptionPage` shows stack traces, source lines and request details to
/// whoever triggers an error. Outside a check of `IsDevelopment()`, it is also enabled in
/// production. Recent ASP.NET Core templates enable it in development by themselves.
pub(crate) struct UnguardedDeveloperExceptionPage(RuleInfo);

impl UnguardedDeveloperExceptionPage {
    pub(crate) fn new() -> Self {
        Self(info(
            "unguarded-developer-exception-page",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-489"],
            "the developer exception page is enabled without checking that the app runs in development",
        ))
    }
}

impl Default for UnguardedDeveloperExceptionPage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnguardedDeveloperExceptionPage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["UseDeveloperExceptionPage", "UseDatabaseErrorPage"]) {
            let guarded = call.node.ancestors().any(|a| {
                (a.kind() == IF_STMT || a.kind() == CONDITIONAL_EXPR)
                    && a.first_child().is_some_and(|c| c.text().windows(11).any(|w| w == b"Development"))
            });
            if !guarded {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{name}` is enabled in every environment"))
                    .note("enable it only when `IsDevelopment()` is true")
                    .emit();
            }
        }
    }
}

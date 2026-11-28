use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{MEMBER_ACCESS, NAME_REF, TYPE_ARGS};
use tx0_rule::{Context, Rule};

use crate::syntax::calls_named;

use super::info;

/// A `DbContext` tracks the entities it loaded and allows one operation at a time. As a
/// singleton it is shared by all requests at once, which throws on concurrent use, and its
/// change tracker grows for the lifetime of the app. `AddDbContext` registers it per scope;
/// `AddDbContextFactory` gives singletons a way to create short-lived contexts.
pub(crate) struct SingletonDbContext(RuleInfo);

impl SingletonDbContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "singleton-db-context",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an Entity Framework `DbContext` is registered as a singleton, though it is not thread-safe",
        ))
    }
}

impl Default for SingletonDbContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingletonDbContext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["AddSingleton"]) {
            let callee = call.node.first_child();
            let args = callee.and_then(|c| {
                if c.kind() == MEMBER_ACCESS || c.kind() == NAME_REF { c.child(TYPE_ARGS) } else { None }
            });
            let Some(args) = args else { continue };
            let registered = args.children().last().map(|t| t.text().to_vec()).unwrap_or_default();
            if registered.ends_with(b"DbContext") {
                let shown = String::from_utf8_lossy(&registered).into_owned();
                cx.report(call.node, format!("`{shown}` is registered as a singleton"))
                    .note("use `AddDbContext` or `AddDbContextFactory`")
                    .emit();
            }
        }
    }
}

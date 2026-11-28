use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{angular, info};

/// Angular calls `ngOnInit`, `ngOnChanges`, `ngDoCheck` and the `ngAfter...` hooks only on
/// components and directives. On a service decorated with `@Injectable`, or on a pipe,
/// only `ngOnDestroy` runs; the other hooks are dead code whose work never happens.
///
/// Reported are lifecycle methods other than `ngOnDestroy` in classes decorated with
/// `@Injectable`, `@Pipe` or `@NgModule`.
pub(crate) struct LifecycleHookInService(RuleInfo);

impl LifecycleHookInService {
    pub(crate) fn new() -> Self {
        Self(info(
            "lifecycle-hook-in-service",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a service or pipe defines a component lifecycle hook that Angular never calls on it",
        ))
    }
}

impl Default for LifecycleHookInService {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LifecycleHookInService {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            if !matches!(class.kind, "Injectable" | "Pipe" | "NgModule") {
                continue;
            }
            for (name, method) in class.methods() {
                if name != "ngOnDestroy" && angular::LIFECYCLE.iter().any(|(hook, _)| *hook == name) {
                    let token =
                        crate::syntax::member_name_token(method).expect("a lifecycle method has a name");
                    cx.report_span(
                        crate::syntax::token_span(token),
                        crate::symbol(method),
                        format!("Angular never calls `{name}` on a class decorated with `@{}`", class.kind),
                    )
                    .emit();
                }
            }
        }
    }
}

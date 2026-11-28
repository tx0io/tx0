use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::BLOCK;

use super::{angular, info};

/// Angular calls each lifecycle hook a class defines, also when it does nothing, and an
/// empty hook suggests work that was planned and forgotten. Generated components often
/// start with an empty `ngOnInit`.
///
/// Reported are lifecycle methods such as `ngOnInit` or `ngOnDestroy` with an empty body
/// and no comment, in Angular classes.
pub(crate) struct EmptyLifecycleHook(RuleInfo);

impl EmptyLifecycleHook {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-lifecycle-hook",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an Angular lifecycle hook has an empty body",
        ))
    }
}

impl Default for EmptyLifecycleHook {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyLifecycleHook {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            for (name, method) in class.methods() {
                if !angular::LIFECYCLE.iter().any(|(hook, _)| *hook == name) {
                    continue;
                }
                let Some(body) = method.child(BLOCK) else { continue };
                if body.children().next().is_none() && !crate::syntax::contains_comment(body) {
                    let token =
                        crate::syntax::member_name_token(method).expect("a lifecycle method has a name");
                    cx.report_span(
                        crate::syntax::token_span(token),
                        crate::symbol(method),
                        format!("`{name}` is empty"),
                    )
                    .emit();
                }
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{angular, info};

/// Angular finds hooks by their names, so a misspelled one such as `ngOnInt` is silently
/// never called. Implementing the interface, as `OnInit`, makes the compiler check the
/// name and signature.
///
/// Reported are lifecycle methods of Angular classes whose interface is not listed in
/// `implements`.
pub(crate) struct LifecycleHookWithoutInterface(RuleInfo);

impl LifecycleHookWithoutInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "lifecycle-hook-without-interface",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an Angular class defines a lifecycle hook without implementing its interface",
        ))
    }
}

impl Default for LifecycleHookWithoutInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LifecycleHookWithoutInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            let implemented = class.implements();
            for (name, method) in class.methods() {
                let Some((_, interface)) = angular::LIFECYCLE.iter().find(|(hook, _)| *hook == name) else {
                    continue;
                };
                if !implemented
                    .iter()
                    .any(|i| *i == interface.as_bytes() || i.ends_with(format!(".{interface}").as_bytes()))
                {
                    let token =
                        crate::syntax::member_name_token(method).expect("a lifecycle method has a name");
                    cx.report_span(
                        crate::syntax::token_span(token),
                        crate::symbol(method),
                        format!("`{name}` is defined, but the class does not implement `{interface}`"),
                    )
                    .emit();
                }
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, vue};

/// Mixins merge their options into a component, so the origin of a property or method is
/// not visible where it is used, names from different mixins collide silently, and
/// dependencies between mixins stay implicit. Composables return what they provide
/// explicitly.
///
/// Reported are `mixins` options of components.
pub(crate) struct VueMixinsOption(RuleInfo);

impl VueMixinsOption {
    pub(crate) fn new() -> Self {
        Self(info(
            "vue-mixins-option",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a Vue component takes part of its behaviour from mixins",
        ))
    }
}

impl Default for VueMixinsOption {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VueMixinsOption {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            if let Some(mixins) = vue::member(options, "mixins") {
                cx.report(mixins, "this component takes behaviour from mixins, whose members are implicit")
                    .emit();
            }
        }
    }
}

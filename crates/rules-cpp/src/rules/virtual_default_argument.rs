use tx0_cpp::kind::{CLASS_SPEC, EQ};

use crate::cxx::{class_members, params};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Default arguments are filled in at compile time from the declaration the call sees: calling
/// an override through a base pointer uses the base's defaults, even when the override
/// declares others. Overloads or a non-virtual wrapper keep the defaults in one place.
pub(crate) struct VirtualDefaultArgument(RuleInfo);

impl VirtualDefaultArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "virtual-default-argument",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a virtual function has default arguments, which come from the static type of the call and not from the override that runs",
        ))
    }
}

impl Default for VirtualDefaultArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VirtualDefaultArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("virtual") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                if !member.is_virtual() {
                    continue;
                }
                let Some(param) = params(function).into_iter().find(|p| p.child_token(EQ).is_some()) else {
                    continue;
                };
                cx.report(param, "this virtual function has a default argument")
                    .note("the default of the declaration the caller sees is used, not that of the override that runs")
                    .emit();
            }
        }
    }
}

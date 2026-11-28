use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{angular, calls, info};
use crate::syntax::{Constant, constant};

/// Standalone components import what they use themselves, which makes their dependencies
/// visible and lets the build drop what is unused. Angular makes them the default, and
/// `standalone: false` ties the class to an `NgModule` instead.
///
/// Reported are `standalone: false` properties in the metadata of `@Component`,
/// `@Directive` and `@Pipe`.
pub(crate) struct NonStandaloneComponent(RuleInfo);

impl NonStandaloneComponent {
    pub(crate) fn new() -> Self {
        Self(info(
            "non-standalone-component",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an Angular class sets `standalone: false` and depends on an `NgModule`",
        ))
    }
}

impl Default for NonStandaloneComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NonStandaloneComponent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            if !matches!(class.kind, "Component" | "Directive" | "Pipe") {
                continue;
            }
            if let Some(flag) = class
                .metadata
                .and_then(|m| calls::property(m, "standalone"))
                .filter(|v| constant(*v) == Some(Constant::Bool(false)))
            {
                cx.report(flag, "this class opts out of the standalone architecture").emit();
            }
        }
    }
}

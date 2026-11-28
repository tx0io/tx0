use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{angular, calls, info};

/// Inputs listed as strings in the decorator's metadata are far from the properties they
/// bind, are not checked by the compiler and are easy to miss. `@Input()` or `input()` on
/// the property keeps the declaration where the property is.
///
/// Reported are `inputs` properties in the metadata of `@Component` and `@Directive`.
pub(crate) struct InputsMetadataProperty(RuleInfo);

impl InputsMetadataProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "inputs-metadata-property",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an Angular component or directive declares its inputs in the `inputs` list of its metadata",
        ))
    }
}

impl Default for InputsMetadataProperty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InputsMetadataProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            if class.kind != "Component" && class.kind != "Directive" {
                continue;
            }
            if let Some(inputs) = class.metadata.and_then(|m| calls::property(m, "inputs")) {
                cx.report(inputs, "inputs are declared in the metadata instead of on their properties")
                    .emit();
            }
        }
    }
}

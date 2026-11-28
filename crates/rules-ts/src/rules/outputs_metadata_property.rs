use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{angular, calls, info};

/// Outputs listed as strings in the decorator's metadata are far from the properties they
/// bind, are not checked by the compiler and are easy to miss. `@Output()` or `output()` on
/// the property keeps the declaration where the property is.
///
/// Reported are `outputs` properties in the metadata of `@Component` and `@Directive`.
pub(crate) struct OutputsMetadataProperty(RuleInfo);

impl OutputsMetadataProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "outputs-metadata-property",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an Angular component or directive declares its outputs in the `outputs` list of its metadata",
        ))
    }
}

impl Default for OutputsMetadataProperty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutputsMetadataProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in angular::classes(cx) {
            if class.kind != "Component" && class.kind != "Directive" {
                continue;
            }
            if let Some(outputs) = class.metadata.and_then(|m| calls::property(m, "outputs")) {
                cx.report(outputs, "outputs are declared in the metadata instead of on their properties")
                    .emit();
            }
        }
    }
}

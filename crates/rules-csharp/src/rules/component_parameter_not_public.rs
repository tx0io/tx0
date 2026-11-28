use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{NAME, PROPERTY_DECL, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_attribute, has_modifier, name_text, uses_namespace};

use super::info;

/// Blazor sets component parameters through public properties. A `[Parameter]` on a private,
/// protected or internal property compiles, but the renderer throws when a parent passes the
/// value.
pub(crate) struct ComponentParameterNotPublic(RuleInfo);

impl ComponentParameterNotPublic {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-parameter-not-public",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Blazor `[Parameter]` property is not public, so the component cannot receive it",
        ))
    }
}

impl Default for ComponentParameterNotPublic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentParameterNotPublic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Parameter"]) {
            return;
        }
        if !uses_namespace(cx, "Microsoft.AspNetCore.Components") {
            return;
        }
        for prop in cx.nodes_of(PROPERTY_DECL) {
            if has_attribute(prop, "Parameter") && !has_modifier(prop, PUBLIC_KW) {
                let name = name_text(prop);
                cx.report(prop.child(NAME).unwrap_or(prop), format!("the parameter `{name}` is not public"))
                    .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ACCESSOR, ACCESSOR_LIST, ARROW_BODY, BLOCK, NAME, PROPERTY_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_attribute, name_text, uses_namespace};

use super::info;

/// Blazor assigns parameters each time the parent renders, in an order it chooses. Logic in
/// a parameter's setter therefore runs more often than expected and may see other parameters
/// not yet set; it can also overwrite state the component changed itself. Plain auto
/// properties, with the logic in `OnParametersSet`, avoid that.
pub(crate) struct ComponentParameterWithLogic(RuleInfo);

impl ComponentParameterWithLogic {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-parameter-with-logic",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Blazor `[Parameter]` property has code in its accessors, which runs on every render of the parent",
        ))
    }
}

impl Default for ComponentParameterWithLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentParameterWithLogic {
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
            if !has_attribute(prop, "Parameter") && !has_attribute(prop, "CascadingParameter") {
                continue;
            }
            let with_body = prop.child(ARROW_BODY).is_some()
                || prop.child(ACCESSOR_LIST).is_some_and(|l| {
                    l.children()
                        .filter(|a| a.kind() == ACCESSOR)
                        .any(|a| a.child(BLOCK).is_some() || a.child(ARROW_BODY).is_some())
                });
            if with_body {
                let name = name_text(prop);
                cx.report(
                    prop.child(NAME).unwrap_or(prop),
                    format!("the parameter `{name}` has code in its accessors"),
                )
                .note("use an auto property and `OnParametersSet`")
                .emit();
            }
        }
    }
}

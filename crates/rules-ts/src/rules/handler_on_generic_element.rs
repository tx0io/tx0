use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A generic element with a click handler acts as a control that assistive technology does
/// not announce, since it has no role. A `<button>`, or a role with keyboard support,
/// tells users what it is.
///
/// Reported are click, mouse button and key handlers on `<div>` and `<span>` without a
/// `role`, unless they spread attributes or are hidden with `aria-hidden`.
pub(crate) struct HandlerOnGenericElement(RuleInfo);

impl HandlerOnGenericElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "handler-on-generic-element",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `<div>` or `<span>` without a role reacts to clicks or keys",
        ))
    }
}

impl Default for HandlerOnGenericElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HandlerOnGenericElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if (tag.name != "div" && tag.name != "span")
                || tag.spread
                || tag.has("role")
                || tag.set("aria-hidden")
            {
                continue;
            }
            let Some(handler) = a11y::INTERACTIVE_HANDLERS.iter().find_map(|h| tag.attribute(h)) else {
                continue;
            };
            cx.report(
                handler,
                format!("this `<{}>` has no role but acts as a control through this handler", tag.name),
            )
            .emit();
        }
    }
}

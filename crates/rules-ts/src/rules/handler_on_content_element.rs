use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// A click handler on a heading or list item makes it a control for mouse users, while
/// assistive technology still announces content and keyboard users cannot reach it. A
/// button inside the element, or a widget role with keyboard support, serves everyone.
///
/// Reported are click, mouse button and key handlers on `<li>`, `<h1>` to `<h6>`, `<p>`,
/// `<img>`, `<article>`, table cells and similar elements that have no widget role, unless
/// they spread attributes.
pub(crate) struct HandlerOnContentElement(RuleInfo);

impl HandlerOnContentElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "handler-on-content-element",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an element with a meaning of its own as content, such as a list item or heading, reacts to clicks or keys",
        ))
    }
}

impl Default for HandlerOnContentElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HandlerOnContentElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if !a11y::CONTENT_ELEMENTS.contains(&tag.name.as_str()) || tag.spread {
                continue;
            }
            if tag.value("role").is_some_and(|v| v.text().is_none())
                || tag.role().is_some_and(|r| a11y::INTERACTIVE_ROLES.contains(&r.as_str()))
            {
                continue;
            }
            let Some(handler) = a11y::INTERACTIVE_HANDLERS.iter().find_map(|h| tag.attribute(h)) else {
                continue;
            };
            cx.report(
                handler,
                format!("`<{}>` is content, but this handler makes it act as a control", tag.name),
            )
            .emit();
        }
    }
}

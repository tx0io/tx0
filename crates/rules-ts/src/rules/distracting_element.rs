use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Moving and blinking text is hard to read and distracts people with attention or vision
/// impairments; flashing can trigger seizures. Both elements are obsolete in HTML.
///
/// Reported are `<marquee>` and `<blink>` elements.
pub(crate) struct DistractingElement(RuleInfo);

impl DistractingElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "distracting-element",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `<marquee>` or `<blink>` element moves or flashes its content",
        ))
    }
}

impl Default for DistractingElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DistractingElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name == "marquee" || tag.name == "blink" {
                cx.report(
                    tag.opening,
                    format!("`<{}>` moves or flashes its content, which distracts and is obsolete", tag.name),
                )
                .emit();
            }
        }
    }
}

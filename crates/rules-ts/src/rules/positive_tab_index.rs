use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Elements with a positive `tabIndex` are visited first, in the order of their values,
/// before everything else on the page. The keyboard order then differs from the visual
/// order and breaks as soon as another component adds such a value. `0` puts an element in
/// the normal order and `-1` makes it focusable by script only.
///
/// Reported are literal values above 0.
pub(crate) struct PositiveTabIndex(RuleInfo);

impl PositiveTabIndex {
    pub(crate) fn new() -> Self {
        Self(info(
            "positive-tab-index",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element has a `tabIndex` above 0, which moves it ahead of the page order",
        ))
    }
}

impl Default for PositiveTabIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PositiveTabIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            let Some(attr) = tag.attribute("tabIndex") else { continue };
            let positive =
                tag.text("tabIndex").and_then(|t| t.trim().parse::<f64>().ok()).is_some_and(|n| n > 0.0);
            if positive {
                cx.report(attr, "this `tabIndex` above 0 moves the element ahead of the page's own order")
                    .emit();
            }
        }
    }
}

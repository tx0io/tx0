use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// `scope` tells assistive technology which cells a `<th>` is the header of. On any other
/// element it means nothing, and the cells it was meant to describe stay without a header.
///
/// Reported are `scope` attributes on elements other than `<th>`.
pub(crate) struct ScopeOnNonHeaderCell(RuleInfo);

impl ScopeOnNonHeaderCell {
    pub(crate) fn new() -> Self {
        Self(info(
            "scope-on-non-header-cell",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the `scope` attribute is set on an element other than a table header cell",
        ))
    }
}

impl Default for ScopeOnNonHeaderCell {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScopeOnNonHeaderCell {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name == "th" {
                continue;
            }
            if let Some(attr) = tag.attribute("scope") {
                cx.report(attr, format!("`scope` has no meaning on `<{}>`, only on `<th>`", tag.name)).emit();
            }
        }
    }
}

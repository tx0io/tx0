use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee_name, string_constant};

/// `element.dataset` exposes the `data-` attributes of an element as properties, with
/// their names in camel case. `getAttribute("data-user-id")` does the same with a string
/// that has to be kept in sync by hand.
///
/// Reported are calls of `getAttribute`, `setAttribute`, `hasAttribute` and
/// `removeAttribute` whose first argument is a string literal starting with `data-`.
pub(crate) struct DataAttributeViaGetAttribute(RuleInfo);

impl DataAttributeViaGetAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "data-attribute-via-get-attribute",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `data-` attribute is read or written through `getAttribute` or `setAttribute` instead of `dataset`",
        ))
    }
}

impl Default for DataAttributeViaGetAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DataAttributeViaGetAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("\"data-") && !cx.text().contains("'data-") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = callee_name(call) else { continue };
            if !matches!(name, "getAttribute" | "setAttribute" | "hasAttribute" | "removeAttribute") {
                continue;
            }
            let Some(attr) = arguments(call).first().and_then(|a| string_constant(*a)) else { continue };
            if attr.starts_with("data-") && attr.len() > 5 {
                cx.report(call, format!("`{attr}` is available as a property of `dataset`")).emit();
            }
        }
    }
}

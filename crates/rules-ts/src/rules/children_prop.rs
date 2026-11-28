use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::JSX_ATTRIBUTE;

use super::info;
use crate::jsx::attribute_name;

/// JSX puts the content between an element's tags into `children`. Passing it as an
/// attribute as well hides it from readers looking for the content, and when both are
/// given, the nested children win silently.
///
/// Reported are `children` attributes in JSX.
pub(crate) struct ChildrenProp(RuleInfo);

impl ChildrenProp {
    pub(crate) fn new() -> Self {
        Self(info(
            "children-prop",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "children are passed through a `children` attribute instead of between the tags",
        ))
    }
}

impl Default for ChildrenProp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ChildrenProp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("children") {
            return;
        }
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            if attribute_name(attr).as_deref() == Some("children") {
                cx.report(attr, "`children` is passed as an attribute instead of between the tags").emit();
            }
        }
    }
}

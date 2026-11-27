use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT};

use super::info;
use crate::jsx::{attribute_name, attributes};
use crate::syntax::recovered;

/// `<input value={a} onChange={f} value={b} />`: when an element lists an attribute twice,
/// the last one wins and the first is silently ignored. Usually one of them was meant to
/// be another attribute, or a merge left both behind.
pub(crate) struct RepeatedJsxAttribute(RuleInfo);

impl RepeatedJsxAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-jsx-attribute",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a JSX element sets the same attribute twice, and the first value is ignored",
        ))
    }
}

impl Default for RepeatedJsxAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedJsxAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT] {
            for open in cx.nodes_of(kind) {
                let element = if kind == JSX_OPENING_ELEMENT { open.parent().unwrap_or(open) } else { open };
                let mut seen: Vec<String> = Vec::new();
                for attr in attributes(element) {
                    let Some(name) = attribute_name(attr) else { continue };
                    if seen.contains(&name) {
                        if !recovered(attr) {
                            cx.report(
                                attr,
                                format!("`{name}` is already set on this element; this one wins"),
                            )
                            .emit();
                        }
                    } else {
                        seen.push(name);
                    }
                }
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_ELEMENT, JSX_SELF_CLOSING_ELEMENT};

use super::info;
use crate::jsx::{attribute, children, tag_name, text_tokens};
use crate::syntax::recovered;

/// Two ways to give an element content it cannot hold, both of which make React throw when
/// it renders:
///
/// - `<div dangerouslySetInnerHTML={...}>text</div>`: an element with
///   `dangerouslySetInnerHTML` cannot also have children, whether written between its tags
///   or as a `children` attribute.
/// - `<img src={url}>caption</img>`, `<br children="x" />`: void elements such as `img`,
///   `br`, `input` and `hr` cannot have children at all.
///
/// Whitespace between the tags does not count as children.
pub(crate) struct ElementContentConflict(RuleInfo);

impl ElementContentConflict {
    pub(crate) fn new() -> Self {
        Self(info(
            "element-content-conflict",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a JSX element has children together with `dangerouslySetInnerHTML`, or is a void element with children",
        ))
    }
}

impl Default for ElementContentConflict {
    fn default() -> Self {
        Self::new()
    }
}

const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track",
    "wbr",
];

impl Rule for ElementContentConflict {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [JSX_ELEMENT, JSX_SELF_CLOSING_ELEMENT] {
            for element in cx.nodes_of(kind) {
                let between = !children(element).is_empty()
                    || text_tokens(element).iter().any(|t| !t.text().iter().all(u8::is_ascii_whitespace));
                let has_children = between || attribute(element, "children").is_some();
                if !has_children || recovered(element) {
                    continue;
                }
                let Some(tag) = tag_name(element) else { continue };
                let anchor = crate::jsx::opening(element).unwrap_or(element);
                if attribute(element, "dangerouslySetInnerHTML").is_some() {
                    cx.report(anchor, "an element with `dangerouslySetInnerHTML` cannot also have children")
                        .emit();
                } else if VOID.contains(&tag.as_str()) {
                    cx.report(anchor, format!("`<{tag}>` is a void element and cannot have children")).emit();
                }
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_ELEMENT, JSX_EXPRESSION, JSX_SELF_CLOSING_ELEMENT, JSX_TEXT};

use super::{a11y, info};

/// A label names a form control for assistive technology and enlarges its click target, but
/// only when it is tied to the control: by `htmlFor` with the control's id, or by
/// containing it. A label without text names nothing.
///
/// Reported are `<label>` elements without `htmlFor` whose content is only text and
/// literal elements other than form controls, and labels without any text, `aria-label`
/// or expression content. Labels that spread attributes, or contain components or
/// expressions, which may render a control or text, are left alone.
pub(crate) struct LabelWithoutControl(RuleInfo);

impl LabelWithoutControl {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-without-control",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `<label>` neither names a control with `htmlFor` nor contains one, or has no text",
        ))
    }
}

impl Default for LabelWithoutControl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabelWithoutControl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "label" || tag.spread {
                continue;
            }
            let mut unknown = false;
            let mut control = false;
            let mut text = false;
            for node in tag.element.descendants().skip(1) {
                let kind = node.kind();
                if kind == JSX_EXPRESSION {
                    unknown = true;
                } else if kind == JSX_ELEMENT || kind == JSX_SELF_CLOSING_ELEMENT {
                    match crate::jsx::tag_name(node) {
                        Some(n)
                            if matches!(
                                n.as_str(),
                                "input" | "select" | "textarea" | "meter" | "output" | "progress"
                            ) =>
                        {
                            control = true;
                        }
                        Some(n)
                            if n.starts_with(|c: char| c.is_ascii_lowercase())
                                && !n.contains(['.', ':', '-']) => {}
                        _ => unknown = true,
                    }
                }
            }
            for token in tag.element.tokens() {
                if token.kind() == JSX_TEXT && token.text().iter().any(|b| !b.is_ascii_whitespace()) {
                    text = true;
                }
            }
            if unknown || tag.has("children") || tag.has("dangerouslySetInnerHTML") {
                continue;
            }
            if !text && !tag.has("aria-label") && !tag.has("aria-labelledby") {
                cx.report(tag.opening, "this `<label>` has no text to name a control with").emit();
            } else if !control && !tag.has("htmlFor") {
                cx.report(
                    tag.opening,
                    "this `<label>` is tied to no control: it has no `htmlFor` and contains none",
                )
                .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// An `<a>` without `href`, or with `href="#"` or a `javascript:` URL, and an `onClick`
/// does the work of a button while being announced as a link. It is not focusable without
/// `href`, opens a useless new tab on middle click and does not react to Space. A
/// `<button>` fits.
///
/// Reported are `<a>` elements with `onClick` whose `href` is missing, `#`, `#!` or a
/// `javascript:` URL, unless they spread attributes.
pub(crate) struct LinkUsedAsButton(RuleInfo);

impl LinkUsedAsButton {
    pub(crate) fn new() -> Self {
        Self(info(
            "link-used-as-button",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a link without a real destination is used as a button through its click handler",
        ))
    }
}

impl Default for LinkUsedAsButton {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LinkUsedAsButton {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "a" || tag.spread || !tag.has("onClick") {
                continue;
            }
            let reason = match tag.value("href") {
                None => "has no `href`",
                Some(value) => match value.text() {
                    Some(h) if h == "#" || h == "#!" => "leads nowhere with `href=\"#\"`",
                    Some(h) if h.trim_start().to_ascii_lowercase().starts_with("javascript:") => {
                        "has a `javascript:` URL"
                    }
                    _ => continue,
                },
            };
            cx.report(tag.opening, format!("this link {reason} and acts as a button through `onClick`"))
                .emit();
        }
    }
}

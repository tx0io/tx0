use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Screen readers choose their pronunciation by the `lang` of the page, and browsers use
/// it to translate and hyphenate. Without it they guess, often wrongly.
///
/// Reported are `<html>` elements without `lang`, or with an empty one, unless they spread
/// attributes.
pub(crate) struct HtmlWithoutLang(RuleInfo);

impl HtmlWithoutLang {
    pub(crate) fn new() -> Self {
        Self(info(
            "html-without-lang",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the root `<html>` leaves out `lang`, so the language of the page is unknown",
        ))
    }
}

impl Default for HtmlWithoutLang {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HtmlWithoutLang {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "html" || tag.spread {
                continue;
            }
            if !tag.has("lang") || tag.text("lang").is_some_and(|l| l.trim().is_empty()) {
                cx.report(tag.opening, "this `<html>` does not state the language of the page").emit();
            }
        }
    }
}

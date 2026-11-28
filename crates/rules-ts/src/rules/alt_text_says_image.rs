use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Screen readers already announce an `<img>` as an image, so an `alt` text with the words
/// "image", "photo" or "picture" says it twice and pushes the description further back.
///
/// Reported are literal `alt` texts of `<img>` elements that contain one of these words, unless
/// the image is hidden with `aria-hidden`.
pub(crate) struct AltTextSaysImage(RuleInfo);

impl AltTextSaysImage {
    pub(crate) fn new() -> Self {
        Self(info(
            "alt-text-says-image",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an `alt` text calls the image an image, photo or picture",
        ))
    }
}

impl Default for AltTextSaysImage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AltTextSaysImage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if tag.name != "img" || tag.set("aria-hidden") {
                continue;
            }
            let (Some(attr), Some(alt)) = (tag.attribute("alt"), tag.text("alt")) else { continue };
            let lower = alt.to_ascii_lowercase();
            let word = lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .find(|w| matches!(*w, "image" | "photo" | "picture"));
            if let Some(word) = word {
                cx.report(
                    attr,
                    format!("this `alt` text says \"{word}\", which screen readers announce already"),
                )
                .emit();
            }
        }
    }
}

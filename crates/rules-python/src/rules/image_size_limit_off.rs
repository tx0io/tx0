use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{Keyword, keyword_constant, qualified};
use crate::scope::Scopes;

/// `Image.MAX_IMAGE_PIXELS = None` turns off Pillow's guard against decompression bombs: a
/// small compressed image that declares billions of pixels is then decoded in full, and an
/// upload of a few kilobytes takes the memory and the time of the server (CWE-400, CWE-409).
/// A higher limit, sized for the largest image the program expects, keeps the guard.
///
/// Reported is an assignment of `None` to `MAX_IMAGE_PIXELS` of `PIL.Image`, resolved
/// through the imports.
pub(crate) struct ImageSizeLimitOff(RuleInfo);

impl ImageSizeLimitOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "image-size-limit-off",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-400"],
            "Pillow's limit on the number of pixels of an image is turned off",
        ))
    }
}

impl Default for ImageSizeLimitOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImageSizeLimitOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT]).text(&["MAX_IMAGE_PIXELS"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let Some((target, value)) = crate::syntax::two_children(stmt) else { continue };
            if target.kind() != ATTRIBUTE_EXPR || keyword_constant(value) != Some(Keyword::None) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, target).as_deref() != Some("PIL.Image.MAX_IMAGE_PIXELS") {
                continue;
            }
            cx.report(
                stmt,
                "with no pixel limit, a small image file can make Pillow decode billions of pixels",
            )
            .note("raise the limit to the largest size expected instead of turning it off")
            .emit();
        }
    }
}

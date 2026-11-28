use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_ELEMENT, JSX_EXPRESSION, JSX_SELF_CLOSING_ELEMENT};

use super::{a11y, info};

/// People who cannot hear the sound of a video or recording need captions. A
/// `<track kind="captions">` inside the element provides them.
///
/// Reported are `<video>` and `<audio>` elements that are not `muted` and whose content
/// holds no `<track>` with `kind="captions"`. Elements that spread attributes or whose
/// content includes expressions or components, which may render the track, are left alone.
pub(crate) struct VideoWithoutCaptions(RuleInfo);

impl VideoWithoutCaptions {
    pub(crate) fn new() -> Self {
        Self(info(
            "video-without-captions",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `<video>` or `<audio>` element offers no `<track>` of captions",
        ))
    }
}

impl Default for VideoWithoutCaptions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VideoWithoutCaptions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if (tag.name != "video" && tag.name != "audio")
                || tag.spread
                || tag.set("muted")
                || tag.has("children")
            {
                continue;
            }
            let mut unknown = false;
            let mut captions = false;
            for node in tag.element.descendants().skip(1) {
                if node.kind() == JSX_EXPRESSION {
                    unknown = true;
                } else if node.kind() == JSX_ELEMENT || node.kind() == JSX_SELF_CLOSING_ELEMENT {
                    match crate::jsx::tag_name(node).as_deref() {
                        Some("track") => {
                            let kind =
                                crate::jsx::attribute(node, "kind").map(a11y::value).and_then(|v| v.text());
                            match kind {
                                Some(k) if k.eq_ignore_ascii_case("captions") => captions = true,
                                Some(_) => {}
                                None => unknown = true,
                            }
                        }
                        Some("source") => {}
                        _ => unknown = true,
                    }
                }
            }
            if !unknown && !captions {
                cx.report(tag.opening, format!("this `<{}>` has no captions track", tag.name)).emit();
            }
        }
    }
}

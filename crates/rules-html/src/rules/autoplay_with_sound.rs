//! Audio or video that starts playing on its own with sound. It talks over screen readers,
//! and WCAG 2.2 asks for a way to stop sound that plays for more than a few seconds.
//! Media that is `muted` is left alone.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    AutoplayWithSound,
    "autoplay-with-sound",
    Recommended,
    ["accessibility"],
    "media starts playing with sound on its own"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "audio" | "video") || element.templated {
            continue;
        }
        if element.has("autoplay")
            && !element.bound("muted")
            && element.lower("autoplay").as_deref() != Some("false")
        {
            let name = doc.written_name(element);
            at_attr(
                cx,
                &doc,
                element,
                "autoplay",
                format!("the `{name}` plays with sound as soon as the page loads"),
            );
        }
    }
}

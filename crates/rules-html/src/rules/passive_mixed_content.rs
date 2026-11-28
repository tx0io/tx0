//! An image, audio or video loaded over plain `http://`. Browsers upgrade or block it on
//! HTTPS pages and mark the page as not fully secure; on the network it can be read and
//! replaced.

use tx0_rule::Context;

use super::active_mixed_content::insecure;
use crate::doc::Doc;

declare!(
    PassiveMixedContent,
    "passive-mixed-content",
    Strict,
    ["security", "cwe-319"],
    "an image or media file is loaded over unencrypted HTTP"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "img" | "audio" | "video" | "source" | "track") {
            continue;
        }
        let Some(url) = element.value("src") else { continue };
        if insecure(url) {
            let tag = doc.written_name(element);
            super::at_attr(cx, &doc, element, "src", format!("the `{tag}` is loaded over unencrypted HTTP"));
        }
    }
}

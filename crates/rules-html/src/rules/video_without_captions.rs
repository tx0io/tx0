//! A `video` without a `track` of captions or subtitles: people who cannot hear the sound
//! miss what is said. Muted videos, which have no sound to caption, are left alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    VideoWithoutCaptions,
    "video-without-captions",
    Strict,
    ["accessibility"],
    "a video has no captions track"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, video) in doc.named("video") {
        if video.templated || video.bound("muted") {
            continue;
        }
        let captioned = doc.children(index).any(|c| {
            let track = &doc.elements[c];
            track.name == "track" && matches!(track.lower("kind").as_deref(), Some("captions" | "subtitles"))
        });
        if !captioned {
            at_tag(cx, &doc, video, "the video has no `track` with captions or subtitles");
        }
    }
}

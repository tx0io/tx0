//! A `base` element after elements that use URLs, such as stylesheets or scripts in the
//! head. URLs before `base` resolve against the page address, URLs after it against the
//! base, so the same relative URL means two things.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    BaseAfterUrls,
    "base-after-urls",
    Recommended,
    ["bug"],
    "a base element comes after elements that use URLs"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, base) in doc.named("base") {
        if !base.has("href") {
            continue;
        }
        let earlier = doc.elements[..index].iter().find(|e| {
            matches!(e.name.as_str(), "link" | "script" | "img" | "a") && (e.has("href") || e.has("src"))
        });
        if let Some(earlier) = earlier {
            cx.report(doc.tag(base), "elements above resolve their URLs without this base")
                .label(doc.tag(earlier), "uses a URL before the base")
                .emit();
        }
    }
}

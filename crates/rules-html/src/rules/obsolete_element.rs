//! An element that the HTML standard lists as obsolete, such as `center`, `font`,
//! `marquee`, `frame` or `applet`. Browsers keep some of them for old pages, drop others,
//! and none of them has a defined meaning for assistive technology. CSS and current
//! elements do what they did.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    ObsoleteElement,
    "obsolete-element",
    Recommended,
    ["maintainability"],
    "an element is obsolete in HTML"
);

/// Obsolete elements with what replaces them.
const OBSOLETE: &[(&str, &str)] = &[
    ("acronym", "use `abbr`"),
    ("applet", "use `object` or a script"),
    ("basefont", "use CSS"),
    ("bgsound", "use `audio`"),
    ("big", "use CSS"),
    ("blink", "use CSS animations, or nothing"),
    ("center", "use CSS"),
    ("dir", "use `ul`"),
    ("font", "use CSS"),
    ("frame", "use `iframe`"),
    ("frameset", "use `iframe` or a layout in CSS"),
    ("image", "use `img`"),
    ("isindex", "use a form"),
    ("keygen", "use the Web Crypto API"),
    ("listing", "use `pre`"),
    ("marquee", "use CSS animations, or nothing"),
    ("menuitem", "use script"),
    ("nobr", "use CSS"),
    ("noembed", "use `object` with fallback content"),
    ("noframes", "remove it with the frames"),
    ("plaintext", "use `pre`"),
    ("rb", "put the base text directly in `ruby`"),
    ("rtc", "use `rt` for each part"),
    ("spacer", "use CSS"),
    ("strike", "use `del` or `s`"),
    ("tt", "use `code`, `kbd`, `samp` or CSS"),
    ("xmp", "use `pre`"),
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.foreign {
            continue;
        }
        if let Some((_, instead)) = OBSOLETE.iter().find(|(n, _)| *n == element.name) {
            let name = doc.written_name(element);
            at_tag(cx, &doc, element, format!("`<{name}>` is obsolete; {instead}"));
        }
    }
}

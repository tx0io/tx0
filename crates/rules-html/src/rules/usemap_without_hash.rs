//! A `usemap` that does not start with `#`. It must name the map as a fragment, such as
//! `usemap="#nav"`; without the `#` the image has no map.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    UsemapWithoutHash,
    "usemap-without-hash",
    Default,
    ["bug"],
    "an image map reference does not start with a hash sign"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let Some(value) = element.value("usemap") else { continue };
        if !value.is_empty() && !value.starts_with('#') && !element.unknown("usemap") {
            at_attr(
                cx,
                &doc,
                element,
                "usemap",
                format!("`usemap=\"{value}\"` needs a `#` before the map name"),
            );
        }
    }
}

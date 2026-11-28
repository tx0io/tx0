//! A `dir` attribute other than `ltr`, `rtl` or `auto`. Browsers ignore it, and text keeps
//! the direction of its surroundings.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    InvalidDirection,
    "invalid-direction",
    Default,
    ["bug", "accessibility"],
    "a text direction attribute has a value that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.unknown("dir") || element.foreign {
            continue;
        }
        let Some(dir) = element.lower("dir") else { continue };
        if !matches!(dir.as_str(), "ltr" | "rtl" | "auto") {
            at_attr(cx, &doc, element, "dir", format!("`dir=\"{dir}\"` is not `ltr`, `rtl` or `auto`"));
        }
    }
}

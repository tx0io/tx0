//! `onmouseover` without `onfocus`, or `onmouseout` without `onblur`: what the mouse
//! reveals stays hidden from keyboard users.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    HoverWithoutFocus,
    "hover-without-focus",
    Strict,
    ["accessibility"],
    "a mouse hover handler has no keyboard focus counterpart"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for (mouse, focus) in [("onmouseover", "onfocus"), ("onmouseout", "onblur")] {
            if element.has(mouse) && !element.has(focus) && !element.templated {
                at_attr(cx, &doc, element, mouse, format!("`{mouse}` has no `{focus}` for keyboard users"));
            }
        }
    }
}

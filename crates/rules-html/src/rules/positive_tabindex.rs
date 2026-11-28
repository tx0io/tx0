//! A `tabindex` greater than zero: the element is moved ahead of everything else in the
//! keyboard order, which then no longer follows the page. Keyboard users jump around, and
//! every later change of the page has to renumber the indices.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    PositiveTabindex,
    "positive-tabindex",
    Recommended,
    ["accessibility"],
    "an element sets a tabindex above zero"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let Some(value) = element.value("tabindex") else { continue };
        if value.parse::<i64>().is_ok_and(|i| i > 0) {
            at_attr(
                cx,
                &doc,
                element,
                "tabindex",
                format!("`tabindex=\"{value}\"` takes the element out of the page order"),
            );
        }
    }
}

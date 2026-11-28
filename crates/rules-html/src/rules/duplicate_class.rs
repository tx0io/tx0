//! A class written twice in the same `class` attribute. It changes nothing and usually
//! comes from copying.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    DuplicateClass,
    "duplicate-class",
    Strict,
    ["style"],
    "a class is listed twice in one class attribute"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let Some(value) = element.value("class") else { continue };
        let classes: Vec<&str> = value.split_ascii_whitespace().collect();
        if let Some((_, class)) = classes.iter().enumerate().find(|(i, c)| classes[..*i].contains(c)) {
            at_attr(cx, &doc, element, "class", format!("the class `{class}` is listed twice"));
        }
    }
}

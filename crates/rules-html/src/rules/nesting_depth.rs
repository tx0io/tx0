//! Elements nested deeper than the parameter `max`, 32 by default. Deep markup is hard to
//! read and to style, and slows down layout.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    NestingDepth,
    "nesting-depth",
    Strict,
    ["maintainability"],
    "elements are nested deeper than the configured maximum",
    [("max", 32, "the deepest nesting of elements allowed")]
);

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    let doc = Doc::of(cx);
    let mut depth = vec![0usize; doc.elements.len()];
    let mut reported_under: Option<usize> = None;
    for (index, element) in doc.elements.iter().enumerate() {
        depth[index] = element.parent.map_or(1, |p| depth[p] + 1);
        if reported_under.is_some_and(|r| index < doc.elements[r].end) {
            continue;
        }
        if depth[index] > max {
            reported_under = Some(index);
            at_tag(
                cx,
                &doc,
                element,
                format!("the element is nested {} levels deep, more than {max}", depth[index]),
            );
        }
    }
}

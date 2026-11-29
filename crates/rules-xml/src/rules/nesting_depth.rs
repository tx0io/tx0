//! Elements nested deeper than the parameter `max`, 30 by default. Very deep documents
//! are hard to read and to edit by hand.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    NestingDepth,
    "nesting-depth",
    Strict,
    ["maintainability"],
    "elements are nested deeper than the configured maximum",
    [("max", 30, "the deepest nesting of elements allowed")]
);

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    let doc = Doc::of(cx);
    let mut depth = vec![0usize; doc.elements.len()];
    let mut skip_until = 0;
    for (index, element) in doc.elements.iter().enumerate() {
        depth[index] = element.parent.map_or(1, |p| depth[p] + 1);
        if index < skip_until {
            continue;
        }
        if depth[index] > max {
            skip_until = element.end;
            at_tag(
                cx,
                &doc,
                element,
                format!("the element is nested {} levels deep, more than {max}", depth[index]),
            );
        }
    }
}

//! Two elements of a page with the same `id`. The id is meant to be unique: `getElementById`,
//! labels, fragment links and ARIA references all find only the first, so the second
//! element is never reached. Elements inside `template`, which are copied at run time, and
//! files with template code, whose branches may repeat an id on purpose, are left alone.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(DuplicateId, "duplicate-id", Default, ["bug"], "two elements in a page have the same id");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated {
        return;
    }
    for (id, elements) in &doc.ids {
        let [first, rest @ ..] = elements.as_slice() else { continue };
        if id.is_empty() {
            continue;
        }
        let first = &doc.elements[*first];
        for &other in rest {
            let element = &doc.elements[other];
            let attr = element.attr("id").expect("the element has an id");
            cx.report(doc.attr_node(attr), format!("the id `{id}` is used above already"))
                .label(doc.tag(first), "first used here")
                .emit();
        }
    }
}

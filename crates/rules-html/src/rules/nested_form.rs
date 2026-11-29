//! A `form` inside another `form`. The parser drops the inner start tag, so its fields
//! belong to the outer form and its `action` and `method` are lost.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(NestedForm, "nested-form", Default, ["bug"], "a form is nested inside another form");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, form) in doc.named("form") {
        if form.in_template {
            continue;
        }
        if let Some(outer) = doc.ancestors(index).find(|&a| doc.elements[a].name == "form") {
            cx.report(doc.tag(form), "a form inside a form is dropped; its fields join the outer form")
                .label(doc.tag(&doc.elements[outer]), "the outer form")
                .emit();
        }
    }
}

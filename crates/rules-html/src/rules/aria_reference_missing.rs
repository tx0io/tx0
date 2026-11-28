//! An ARIA attribute that refers to an element by id, such as `aria-labelledby` or
//! `aria-controls`, naming an id that no element of the page has. The relation is lost:
//! the name, description or controlled region is missing.

use tx0_rule::Context;

use super::aria::ID_REFERENCES;
use crate::doc::Doc;

declare!(
    AriaReferenceMissing,
    "aria-reference-missing",
    Recommended,
    ["bug", "accessibility"],
    "an aria attribute refers to an id that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    for element in &doc.elements {
        if element.in_template || element.templated {
            continue;
        }
        for name in ID_REFERENCES {
            let Some(attr) = element.attr(name) else { continue };
            let Some(value) = attr.literal() else { continue };
            if let Some(missing) = value.split_ascii_whitespace().find(|id| !doc.ids.contains_key(*id)) {
                cx.report(doc.attr_node(attr), format!("no element has the id `{missing}`")).emit();
            }
        }
    }
}

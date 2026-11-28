//! Two elements of a page with the same `accesskey`: the browser can activate only one of
//! them by the key, and which one differs between browsers.

use std::collections::BTreeMap;

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    DuplicateAccesskey,
    "duplicate-accesskey",
    Recommended,
    ["bug", "accessibility"],
    "two elements share an access key"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.templated {
        return;
    }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (index, element) in doc.elements.iter().enumerate() {
        if element.in_template {
            continue;
        }
        let Some(key) = element.lower("accesskey").filter(|k| !k.is_empty()) else { continue };
        if let Some(&first) = seen.get(&key) {
            let attr = element.attr("accesskey").expect("the attribute is present");
            cx.report(doc.attr_node(attr), format!("the access key `{key}` is used above already"))
                .label(doc.tag(&doc.elements[first]), "first used here")
                .emit();
        } else {
            seen.insert(key, index);
        }
    }
}

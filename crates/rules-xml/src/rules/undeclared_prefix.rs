//! An element or attribute name with a namespace prefix that no `xmlns:` declaration in
//! scope binds, as `<android:foo>` without `xmlns:android`. Namespace-aware parsers reject
//! the document. The prefixes `xml` and `xmlns` are bound by XML itself.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    UndeclaredPrefix,
    "undeclared-prefix",
    Default,
    ["bug"],
    "a name uses a namespace prefix that is not declared"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let doc = Doc::of(cx);
    let mut found = Vec::new();
    for (index, element) in doc.elements.iter().enumerate() {
        let declared = |prefix: &str| {
            prefix == "xml"
                || prefix == "xmlns"
                || std::iter::once(index)
                    .chain(doc.ancestors(index))
                    .any(|i| doc.elements[i].attr(&format!("xmlns:{prefix}")).is_some())
        };
        if let Some(prefix) = element.prefix()
            && !declared(prefix)
        {
            found.push((doc.tag(element), prefix.to_owned()));
        }
        for attr in &element.attrs {
            if let Some((prefix, _)) = attr.name.split_once(':')
                && !declared(prefix)
            {
                found.push((doc.attr_node(attr), prefix.to_owned()));
            }
        }
    }
    for (node, prefix) in found {
        cx.report(node, format!("the prefix `{prefix}` is not declared with `xmlns:{prefix}`")).emit();
    }
}

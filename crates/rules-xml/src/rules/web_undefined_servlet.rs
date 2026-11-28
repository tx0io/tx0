//! A `servlet-mapping` or `filter-mapping` in `web.xml` that names a servlet or filter not
//! defined in the file. The application fails to deploy.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebUndefinedServlet,
    "web-undefined-servlet",
    Default,
    ["bug"],
    "a web.xml mapping names a servlet or filter that is not defined"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let Some(root) = doc.root() else { return };
    if root.local() != "web-app" || root.value("metadata-complete").is_some_and(|v| v == "false") {
        return;
    }
    let mut found = Vec::new();
    for (kind, mapping) in [("servlet", "servlet-mapping"), ("filter", "filter-mapping")] {
        let name_tag = format!("{kind}-name");
        let defined: Vec<String> =
            doc.named(kind).filter_map(|(i, _)| doc.child_text(i, &name_tag)).collect();
        for (index, element) in doc.named(mapping) {
            let Some(name) = doc.child_text(index, &name_tag) else { continue };
            if !defined.contains(&name) && !name.contains("${") {
                found.push((element, kind, name));
            }
        }
    }
    for (element, kind, name) in found {
        at_tag(cx, &doc, element, format!("no {kind} named `{name}` is defined"));
    }
}

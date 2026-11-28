//! A `web-resource-collection` in `web.xml` that lists `http-method` elements. Only those
//! methods are constrained; any other method, even a made-up one, reaches the resource
//! unrestricted (CWE-650).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebMethodConstraint,
    "web-method-constraint",
    Recommended,
    ["security", "cwe-650"],
    "a web.xml constraint covers only the methods it lists"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if doc.root().is_none_or(|r| r.local() != "web-app") {
        return;
    }
    for (index, collection) in doc.named("web-resource-collection") {
        let constrained =
            doc.ancestors(index).next().is_some_and(|c| doc.child(c, "auth-constraint").is_some());
        if constrained && doc.child(index, "http-method").is_some() {
            at_tag(
                cx,
                &doc,
                collection,
                "other HTTP methods than the listed ones bypass the constraint; use `http-method-omission` or no method list",
            );
        }
    }
}

//! The default servlet of `web.xml` configured with `listings` set to `true`. Requests
//! for a directory show its files, including ones never linked (CWE-548).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebDirectoryListing,
    "web-directory-listing",
    Recommended,
    ["security", "cwe-548"],
    "a web server lists the files of directories"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, param) in doc.named("init-param") {
        if doc.child_text(index, "param-name").as_deref() == Some("listings")
            && doc.child_text(index, "param-value").as_deref() == Some("true")
        {
            at_tag(cx, &doc, param, "directory listings show every file of a directory");
        }
    }
}

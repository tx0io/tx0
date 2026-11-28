//! A `web.xml` without an `error-page` for server errors. When something fails, the
//! container shows its default page, often with a stack trace and version numbers
//! (CWE-209).

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    WebMissingErrorPage,
    "web-missing-error-page",
    Strict,
    ["security", "cwe-209"],
    "a web application shows the container's default error page"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let Some(root) = doc.root() else { return };
    if root.local() != "web-app" || doc.named("servlet").next().is_none() {
        return;
    }
    let covered = doc.named("error-page").any(|(i, _)| {
        doc.child_text(i, "error-code").is_some_and(|c| c.starts_with('5'))
            || doc
                .child_text(i, "exception-type")
                .is_some_and(|t| t.ends_with("Throwable") || t.ends_with("Exception"))
            || doc.child(i, "error-code").is_none() && doc.child(i, "exception-type").is_none()
    });
    if !covered {
        at_tag(cx, &doc, root, "server errors show the container's default page");
    }
}

//! A Maven project without `project.build.sourceEncoding`. Resources and sources are then
//! read in the platform encoding, so the build differs between machines.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenMissingEncoding,
    "maven-missing-encoding",
    Strict,
    ["bug"],
    "a Maven project does not set its source encoding"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let Some(root) = doc.elements.iter().position(|e| e.parent.is_none() && e.local() == "project") else {
        return;
    };
    if doc.child(root, "parent").is_some()
        || doc.elements.iter().any(|e| e.local() == "project.build.sourceEncoding" || e.local() == "encoding")
    {
        return;
    }
    at_tag(cx, &doc, &doc.elements[root], "the project does not set `project.build.sourceEncoding`");
}

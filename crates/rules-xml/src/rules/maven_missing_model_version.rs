//! A `pom.xml` in the namespace of model 4.0.0 without `<modelVersion>4.0.0</modelVersion>`.
//! Maven refuses to build it.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenMissingModelVersion,
    "maven-missing-model-version",
    Default,
    ["bug"],
    "a Maven project does not declare its model version"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let Some(root) = doc.elements.iter().position(|e| e.parent.is_none() && e.local() == "project") else {
        return;
    };
    // Projects of model 4.1.0 and later may leave it out; it follows from the namespace.
    if doc.child(root, "modelVersion").is_none()
        && doc.elements[root].value("xmlns") == Some("http://maven.apache.org/POM/4.0.0")
    {
        at_tag(cx, &doc, &doc.elements[root], "the project has no `modelVersion`");
    }
}

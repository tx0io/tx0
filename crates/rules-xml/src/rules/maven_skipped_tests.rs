//! `maven.test.skip` or `skipTests` set to `true` in a `pom.xml`. The tests of the project
//! never run in its builds, also on the build server.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenSkippedTests,
    "maven-skipped-tests",
    Recommended,
    ["bug"],
    "a Maven project turns its tests off"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, element) in doc.elements.iter().enumerate() {
        if !matches!(element.local(), "maven.test.skip" | "skipTests" | "skip") || doc.text(index) != "true" {
            continue;
        }
        if element.local() == "skip"
            && !doc.ancestors(index).any(|a| {
                doc.child_text(a, "artifactId")
                    .is_some_and(|x| x.contains("surefire") || x.contains("failsafe"))
            })
        {
            continue;
        }
        if doc.ancestors(index).any(|a| doc.elements[a].local() == "profile") {
            continue;
        }
        at_tag(cx, &doc, element, "the tests of the project never run");
    }
}

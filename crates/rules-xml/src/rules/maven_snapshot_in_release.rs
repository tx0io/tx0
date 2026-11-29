//! A `-SNAPSHOT` dependency in a project whose own version is a release. The release can
//! never be rebuilt the same way, since the snapshot changes under it.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenSnapshotInRelease,
    "maven-snapshot-in-release",
    Recommended,
    ["bug"],
    "a released Maven project depends on a snapshot"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let Some(root) = doc.elements.iter().position(|e| e.parent.is_none() && e.local() == "project") else {
        return;
    };
    let Some(own) = doc.child_text(root, "version") else { return };
    if own.contains("SNAPSHOT") || own.contains("${") {
        return;
    }
    for (index, version) in doc.named("version") {
        if version.parent.is_some_and(|p| doc.elements[p].local() == "dependency")
            && doc.text(index).ends_with("-SNAPSHOT")
        {
            at_tag(cx, &doc, version, format!("the release `{own}` depends on a snapshot"));
        }
    }
}

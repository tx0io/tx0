//! A dependency without a version in a project that has no parent and no
//! `dependencyManagement` entry for it. Maven refuses to build the project.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenDependencyWithoutVersion,
    "maven-dependency-without-version",
    Recommended,
    ["bug"],
    "a Maven dependency has no version and nothing manages one"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let Some(root) = doc.elements.iter().position(|e| e.parent.is_none() && e.local() == "project") else {
        return;
    };
    if doc.child(root, "parent").is_some() || doc.named("dependencyManagement").next().is_some() {
        return;
    }
    if doc.elements.iter().any(|e| {
        e.local() == "scope"
            && doc.text(doc.elements.iter().position(|x| std::ptr::eq(x, e)).unwrap_or(0)) == "import"
    }) {
        return;
    }
    for (index, dep) in doc.named("dependency") {
        if doc.ancestors(index).any(|a| matches!(doc.elements[a].local(), "plugin" | "exclusions")) {
            continue;
        }
        if doc.child(index, "version").is_none() {
            let artifact = doc.child_text(index, "artifactId").unwrap_or_default();
            at_tag(cx, &doc, dep, format!("the dependency `{artifact}` has no version"));
        }
    }
}

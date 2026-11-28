//! A build plugin without a version in a project that has no parent and does not manage
//! the plugin. Maven picks whatever version its own release defaults to, so the build
//! changes when Maven is upgraded.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenPluginWithoutVersion,
    "maven-plugin-without-version",
    Recommended,
    ["bug"],
    "a Maven build plugin has no version"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let Some(root) = doc.elements.iter().position(|e| e.parent.is_none() && e.local() == "project") else {
        return;
    };
    if doc.child(root, "parent").is_some() {
        return;
    }
    let managed: Vec<String> = doc
        .named("plugin")
        .filter(|(i, _)| doc.ancestors(*i).any(|a| doc.elements[a].local() == "pluginManagement"))
        .filter_map(|(i, _)| doc.child_text(i, "artifactId"))
        .collect();
    for (index, plugin) in doc.named("plugin") {
        if doc
            .ancestors(index)
            .any(|a| matches!(doc.elements[a].local(), "pluginManagement" | "reporting" | "profile"))
        {
            continue;
        }
        if doc.elements[plugin.parent.unwrap_or(index)].local() != "plugins"
            || doc.child(index, "version").is_some()
        {
            continue;
        }
        let Some(artifact) = doc.child_text(index, "artifactId") else { continue };
        if !managed.contains(&artifact) {
            at_tag(cx, &doc, plugin, format!("the plugin `{artifact}` has no version"));
        }
    }
}

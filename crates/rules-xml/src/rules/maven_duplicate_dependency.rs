//! The same dependency, by group and artifact, declared twice in one `dependencies` list.
//! Maven uses the last one and warns; the other version or scope is silently ignored.

use tx0_rule::Context;

use super::is_pom;
use crate::doc::Doc;

declare!(
    MavenDuplicateDependency,
    "maven-duplicate-dependency",
    Default,
    ["bug"],
    "a Maven dependency is declared twice in one list"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let mut found = Vec::new();
    for (list, _) in doc.named("dependencies") {
        let mut seen: Vec<(String, usize)> = Vec::new();
        for dep in doc.children(list).filter(|&c| doc.elements[c].local() == "dependency") {
            let key = format!(
                "{}:{}:{}:{}",
                doc.child_text(dep, "groupId").unwrap_or_default(),
                doc.child_text(dep, "artifactId").unwrap_or_default(),
                doc.child_text(dep, "classifier").unwrap_or_default(),
                doc.child_text(dep, "type").unwrap_or_default()
            );
            if let Some(&(_, first)) = seen.iter().find(|(k, _)| *k == key) {
                found.push((dep, first, key.trim_end_matches(':').to_owned()));
            } else {
                seen.push((key, dep));
            }
        }
    }
    for (dep, first, key) in found {
        cx.report(doc.tag(&doc.elements[dep]), format!("`{key}` is declared above already"))
            .label(doc.tag(&doc.elements[first]), "first declared here")
            .emit();
    }
}

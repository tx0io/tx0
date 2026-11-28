//! The same build plugin declared twice in one `plugins` list. Maven merges or drops one
//! of them with a warning; the configuration of the other is lost.

use tx0_rule::Context;

use super::is_pom;
use crate::doc::Doc;

declare!(
    MavenDuplicatePlugin,
    "maven-duplicate-plugin",
    Default,
    ["bug"],
    "a Maven plugin is declared twice in one list"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let mut found = Vec::new();
    for (list, _) in doc.named("plugins") {
        let mut seen: Vec<(String, usize)> = Vec::new();
        for plugin in doc.children(list).filter(|&c| doc.elements[c].local() == "plugin") {
            let group =
                doc.child_text(plugin, "groupId").unwrap_or_else(|| "org.apache.maven.plugins".to_owned());
            let key = format!("{group}:{}", doc.child_text(plugin, "artifactId").unwrap_or_default());
            if let Some(&(_, first)) = seen.iter().find(|(k, _)| *k == key) {
                found.push((plugin, first, key));
            } else {
                seen.push((key, plugin));
            }
        }
    }
    for (plugin, first, key) in found {
        cx.report(doc.tag(&doc.elements[plugin]), format!("the plugin `{key}` is declared above already"))
            .label(doc.tag(&doc.elements[first]), "first declared here")
            .emit();
    }
}

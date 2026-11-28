//! A Maven repository, plugin repository or distribution target reached over plain
//! `http://`. Artifacts can be replaced on the way (CWE-494), and Maven 3.8.1 and later
//! block such repositories by default.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenInsecureRepository,
    "maven-insecure-repository",
    Recommended,
    ["security", "cwe-494"],
    "a Maven repository is reached over unencrypted HTTP"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, url) in doc.named("url") {
        let parent = url.parent.map(|p| doc.elements[p].local());
        if !matches!(parent, Some("repository" | "pluginRepository" | "snapshotRepository")) {
            continue;
        }
        let text = doc.text(index);
        let lower = text.to_ascii_lowercase();
        if lower.starts_with("http://")
            && !lower.starts_with("http://localhost")
            && !lower.starts_with("http://127.")
        {
            at_tag(cx, &doc, url, format!("the repository `{text}` is reached over unencrypted HTTP"));
        }
    }
}

//! A dependency or plugin version of `LATEST`, `RELEASE` or a range such as `[1.0,)`.
//! Every build may resolve to another version, so builds are not reproducible and a
//! compromised release is picked up automatically.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenDynamicVersion,
    "maven-dynamic-version",
    Recommended,
    ["bug", "security"],
    "a Maven version is resolved anew on every build"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, version) in doc.named("version") {
        let parent = version.parent.map(|p| doc.elements[p].local());
        if !matches!(parent, Some("dependency" | "plugin" | "extension")) {
            continue;
        }
        let text = doc.text(index);
        let dynamic =
            text == "LATEST" || text == "RELEASE" || (text.starts_with(['[', '(']) && text.contains(','));
        if dynamic {
            at_tag(cx, &doc, version, format!("the version `{text}` changes from build to build; pin one"));
        }
    }
}

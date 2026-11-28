//! A dependency with `system` scope and a `systemPath`. Maven deprecated it: the jar must
//! sit at that path on every machine, and it is left out of packaging and of the
//! dependency tree that tools inspect.

use tx0_rule::Context;

use super::{at_tag, is_pom};
use crate::doc::Doc;

declare!(
    MavenSystemScope,
    "maven-system-scope",
    Recommended,
    ["maintainability"],
    "a Maven dependency uses the deprecated system scope"
);

fn check(cx: &mut Context<'_>) {
    if !is_pom(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, scope) in doc.named("scope") {
        if doc.text(index) == "system"
            && scope.parent.is_some_and(|p| doc.elements[p].local() == "dependency")
        {
            at_tag(cx, &doc, scope, "the `system` scope is deprecated; install the jar into a repository");
        }
    }
}

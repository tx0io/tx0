//! A `PackageReference` with a floating version such as `*` or `1.*`. Every restore may
//! pick another version, so builds are not reproducible.

use tx0_rule::Context;

use super::{at_attr, is_msbuild};
use crate::doc::Doc;

declare!(
    DotnetFloatingVersion,
    "dotnet-floating-version",
    Recommended,
    ["bug", "security"],
    "a .NET package reference floats to whatever version is newest"
);

fn check(cx: &mut Context<'_>) {
    if !is_msbuild(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (_, reference) in doc.named("PackageReference") {
        if reference.value("Version").is_some_and(|v| v.contains('*')) {
            at_attr(cx, &doc, reference, "Version", "the version floats; pin it");
        }
    }
}

//! The same `PackageReference` twice in an `MSBuild` project. `NuGet` warns and uses one of
//! them; the other version is ignored.

use tx0_rule::Context;

use super::is_msbuild;
use crate::doc::Doc;

declare!(
    DotnetDuplicatePackage,
    "dotnet-duplicate-package",
    Default,
    ["bug"],
    "a .NET project references the same package twice"
);

fn check(cx: &mut Context<'_>) {
    if !is_msbuild(cx) {
        return;
    }
    let doc = Doc::of(cx);
    let mut seen: Vec<(String, usize, Option<usize>)> = Vec::new();
    let mut found = Vec::new();
    for (index, reference) in doc.named("PackageReference") {
        let Some(name) = reference.value("Include").map(str::to_ascii_lowercase) else { continue };
        let group = reference.parent;
        if doc.elements[group.unwrap_or(index)].attr("Condition").is_some()
            || reference.attr("Condition").is_some()
        {
            continue;
        }
        if let Some(&(_, first, _)) = seen.iter().find(|(n, _, _)| *n == name) {
            found.push((index, first));
        } else {
            seen.push((name, index, group));
        }
    }
    for (index, first) in found {
        cx.report(doc.tag(&doc.elements[index]), "the package is referenced above already")
            .label(doc.tag(&doc.elements[first]), "first reference")
            .emit();
    }
}

//! A .NET project that targets a framework version out of support, such as
//! `netcoreapp3.1` or `net5.0`. It gets no security fixes any more. Libraries that target
//! old frameworks on purpose, to stay usable from old applications, are common, so the
//! rule is strict.

use tx0_rule::Context;

use super::{at_tag, is_msbuild};
use crate::doc::Doc;

declare!(
    DotnetEndOfLifeFramework,
    "dotnet-end-of-life-framework",
    Strict,
    ["security"],
    "a .NET project targets a framework that is out of support"
);

const ENDED: &[&str] = &[
    "netcoreapp1.0",
    "netcoreapp1.1",
    "netcoreapp2.0",
    "netcoreapp2.1",
    "netcoreapp2.2",
    "netcoreapp3.0",
    "netcoreapp3.1",
    "net5.0",
    "net7.0",
    "net45",
    "net451",
    "net452",
    "net40",
    "net35",
    "net20",
];

fn check(cx: &mut Context<'_>) {
    if !is_msbuild(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for element in doc.elements.iter().filter(|e| matches!(e.local(), "TargetFramework" | "TargetFrameworks"))
    {
        let index = doc.elements.iter().position(|e| std::ptr::eq(e, element)).unwrap_or(0);
        let text = doc.text(index).to_ascii_lowercase();
        if let Some(old) = text.split(';').map(str::trim).find(|f| ENDED.contains(f)) {
            at_tag(cx, &doc, element, format!("`{old}` is out of support and gets no security fixes"));
        }
    }
}

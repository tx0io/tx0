//! `AllowUnsafeBlocks` set to `true` in a .NET project. Code in `unsafe` blocks bypasses
//! the memory safety of the runtime.

use tx0_rule::Context;

use super::{at_tag, is_msbuild};
use crate::doc::Doc;

declare!(
    DotnetUnsafeBlocks,
    "dotnet-unsafe-blocks",
    Strict,
    ["security"],
    "a .NET project allows unsafe code"
);

fn check(cx: &mut Context<'_>) {
    if !is_msbuild(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, element) in doc.named("AllowUnsafeBlocks") {
        if doc.text(index).eq_ignore_ascii_case("true") {
            at_tag(cx, &doc, element, "the project allows `unsafe` code");
        }
    }
}

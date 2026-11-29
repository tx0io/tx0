//! A `HintPath` with an absolute path, such as `C:\libs\foo.dll`. The project builds only
//! on machines that have the file at that place.

use tx0_rule::Context;

use super::{at_tag, is_msbuild};
use crate::doc::Doc;

declare!(
    DotnetAbsoluteHintPath,
    "dotnet-absolute-hint-path",
    Recommended,
    ["bug"],
    "a .NET reference points at an absolute path"
);

fn check(cx: &mut Context<'_>) {
    if !is_msbuild(cx) {
        return;
    }
    let doc = Doc::of(cx);
    for (index, hint) in doc.named("HintPath") {
        let text = doc.text(index);
        let bytes = text.as_bytes();
        let absolute = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
            || text.starts_with("\\\\")
            || text.starts_with('/');
        if absolute {
            at_tag(cx, &doc, hint, format!("`{text}` exists only on the machine it was written on"));
        }
    }
}

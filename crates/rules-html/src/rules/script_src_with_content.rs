//! A `script` with `src` that also has code between its tags. The browser runs the file
//! and ignores the inline code, so the code never runs.

use tx0_html::kind::RAW_TEXT;
use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;
use crate::script::{ScriptKind, kind_of};

declare!(
    ScriptSrcWithContent,
    "script-src-with-content",
    Recommended,
    ["bug"],
    "a script with a src attribute also holds inline code, which is ignored"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, script) in doc.named("script") {
        if !script.has("src") || !matches!(kind_of(script), Some(ScriptKind::Classic | ScriptKind::Module)) {
            continue;
        }
        let code = doc.node(script).child_tokens().find(|t| t.kind() == RAW_TEXT);
        let has_code = code.is_some_and(|t| {
            let text = String::from_utf8_lossy(t.text());
            let trimmed = text.trim();
            !trimmed.is_empty() && !trimmed.starts_with("<!--") && !trimmed.starts_with("//")
        });
        if has_code {
            at_tag(cx, &doc, script, "the script loads `src`, so the code between its tags never runs");
        }
    }
}

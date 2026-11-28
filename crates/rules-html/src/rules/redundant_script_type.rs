//! `type="text/javascript"` on a `script`. JavaScript is the default, so the attribute
//! says nothing. The fix removes it.

use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    RedundantScriptType,
    "redundant-script-type",
    Strict,
    ["style"],
    "a script declares the default JavaScript type"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, script) in doc.named("script") {
        let Some(attr) = script.attr("type") else { continue };
        let value = attr.decoded().map(|v| v.trim().to_ascii_lowercase());
        if !matches!(value.as_deref(), Some("text/javascript" | "application/javascript")) {
            continue;
        }
        let node = doc.attr_node(attr);
        let range = node.text_range();
        let start = node
            .first_token()
            .and_then(|t| t.leading_trivia().next())
            .map_or(range.start, |w| w.text_range().start);
        cx.report(node, "JavaScript is the default type of a script")
            .fix(
                Applicability::Safe,
                "remove the `type` attribute",
                vec![Edit { span: Span::new(start, range.end), replacement: String::new() }],
            )
            .emit();
    }
}

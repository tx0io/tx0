//! `type="text/css"` on a `style` element or a stylesheet `link`. CSS is the default, so
//! the attribute says nothing. The fix removes it.

use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    RedundantStyleType,
    "redundant-style-type",
    Strict,
    ["style"],
    "a style element or stylesheet link declares the default CSS type"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let stylesheet = element.name == "style"
            || element.name == "link"
                && element
                    .lower("rel")
                    .is_some_and(|r| r.split_ascii_whitespace().any(|t| t == "stylesheet"));
        if !stylesheet {
            continue;
        }
        let Some(attr) = element.attr("type") else { continue };
        if attr.decoded().map(|v| v.trim().to_ascii_lowercase()).as_deref() != Some("text/css") {
            continue;
        }
        let node = doc.attr_node(attr);
        let range = node.text_range();
        let start = node
            .first_token()
            .and_then(|t| t.leading_trivia().next())
            .map_or(range.start, |w| w.text_range().start);
        cx.report(node, "CSS is the default type of a stylesheet")
            .fix(
                Applicability::Safe,
                "remove the `type` attribute",
                vec![Edit { span: Span::new(start, range.end), replacement: String::new() }],
            )
            .emit();
    }
}

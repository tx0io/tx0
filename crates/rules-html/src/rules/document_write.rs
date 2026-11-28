//! `document.write` or `document.writeln` in an inline script. While the page loads, it
//! blocks the parser and, on slow connections, browsers may refuse to run scripts it
//! inserts; after loading, it replaces the whole page.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR, NAME_REF};

use crate::script::Scripts;

declare!(
    DocumentWrite,
    "document-write",
    Recommended,
    ["performance", "bug"],
    "an inline script writes into the document while it is parsed"
);

fn check(cx: &mut Context<'_>) {
    let scripts = Scripts::of(cx);
    let symbol = crate::symbol(cx.tree().node(tx0_syntax::NodeId::ROOT));
    for script in &scripts.0 {
        let Some(tree) = &script.tree else { continue };
        for node in tree.root().descendants().filter(|n| n.kind() == CALL_EXPR) {
            let Some(callee) = node.first_child().filter(|c| c.kind() == MEMBER_EXPR) else { continue };
            let object = callee.first_child();
            let method = callee.last_token().map(tx0_syntax::SyntaxToken::text);
            if object.is_some_and(|o| o.kind() == NAME_REF && o.text() == b"document")
                && matches!(method, Some(b"write" | b"writeln"))
            {
                let range = callee.text_range();
                cx.report_span(
                    Span::new(script.offset + range.start, script.offset + range.end),
                    symbol.clone(),
                    "`document.write` blocks the page while it loads and replaces it afterwards",
                )
                .emit();
            }
        }
    }
}

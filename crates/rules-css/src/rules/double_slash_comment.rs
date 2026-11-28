//! A line starting with `//` in a plain CSS file. CSS has only `/* */` comments: the text
//! becomes part of the next selector or declaration, which is dropped.

use tx0_css::Dialect;
use tx0_css::kind::{DECLARATION, RULE, SLASH};
use tx0_diagnostics::Span;
use tx0_rule::Context;

use crate::syntax::dialect;

declare!(
    DoubleSlashComment,
    "double-slash-comment",
    Default,
    ["bug"],
    "a line comment in plain CSS breaks the rule after it"
);

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::CSS {
        return;
    }
    let mut found = Vec::new();
    for node in cx.nodes_of(RULE).chain(cx.nodes_of(DECLARATION)) {
        let Some(first) = node.first_token() else { continue };
        let second = first.next_token();
        if first.kind() == SLASH
            && second.is_some_and(|s| s.kind() == SLASH && s.leading_trivia().next().is_none())
        {
            let range = first.text_range();
            found.push((Span::new(range.start, range.end + 1), crate::symbol(node)));
        }
    }
    for (span, symbol) in found {
        cx.report_span(span, symbol, "`//` does not start a comment in CSS; the rule after it is dropped")
            .emit();
    }
}

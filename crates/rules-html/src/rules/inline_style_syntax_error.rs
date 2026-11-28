//! A `style` element or `style` attribute that is not valid CSS, such as an unclosed
//! block or a declaration without a colon. The browser drops the broken part, often with
//! everything after it up to the next `}`. Styles with template code are not parsed.

use tx0_diagnostics::Span;
use tx0_html::kind::RAW_TEXT;
use tx0_rule::Context;

use crate::doc::{Doc, has_template_code};

declare!(
    InlineStyleSyntaxError,
    "inline-style-syntax-error",
    Default,
    ["bug"],
    "an inline style sheet or style attribute has a syntax error"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let mut found = Vec::new();
    for element in &doc.elements {
        if element.templated {
            continue;
        }
        if element.name == "style" && element.lower("type").is_none_or(|t| t.is_empty() || t == "text/css") {
            let Some(token) = doc.node(element).child_tokens().find(|t| t.kind() == RAW_TEXT) else {
                continue;
            };
            let Ok(css) = std::str::from_utf8(token.text()) else { continue };
            if has_template_code(css) || css.contains("<!--") {
                continue;
            }
            let tree = tx0_css::parse(css.as_bytes(), tx0_css::Dialect::CSS);
            if let Some(error) = tree.errors().first() {
                let at = token.text_range().start + error.range.start;
                found.push((at, error.message.clone(), crate::symbol(doc.node(element))));
            }
        }
        let Some(attr) = element.attr("style") else { continue };
        let Some(value) = attr.literal() else { continue };
        if value.trim().is_empty() || has_template_code(value) || value.contains(['{', '}']) {
            continue;
        }
        // Declarations of a style attribute are parsed as the block of a rule.
        let wrapped = format!("x{{{value}}}");
        let tree = tx0_css::parse(wrapped.as_bytes(), tx0_css::Dialect::CSS);
        if let Some(error) = tree.errors().first() {
            let node = doc.attr_node(attr);
            let quote = u32::from(node.text().ends_with(b"\"") || node.text().ends_with(b"'"));
            let value_start = node.text_range().end - quote - u32::try_from(value.len()).unwrap_or(0);
            let at = value_start
                + error.range.start.saturating_sub(2).min(u32::try_from(value.len()).unwrap_or(0));
            found.push((at, error.message.clone(), crate::symbol(node)));
        }
    }
    for (at, message, symbol) in found {
        cx.report_span(Span::new(at, at), symbol, format!("the CSS does not parse: {message}")).emit();
    }
}

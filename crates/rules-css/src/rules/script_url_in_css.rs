//! A `javascript:` URL in `url()`. Old browsers ran it when loading the resource; no
//! stylesheet needs one, and its presence suggests injected content (CWE-79).

use tx0_css::kind::{FUNCTION, PRELUDE, STRING, URL, VALUE};
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(
    ScriptUrlInCss,
    "script-url-in-css",
    Default,
    ["security", "cwe-79"],
    "a url() in a stylesheet holds a javascript: URL"
);

/// The address of a `url()`, from an unquoted URL token or a function with a string.
pub(crate) fn addresses<'a>(cx: &Context<'a>) -> Vec<(tx0_syntax::SyntaxNode<'a>, String)> {
    let mut out = Vec::new();
    for node in cx.nodes_of(VALUE).chain(cx.nodes_of(PRELUDE)) {
        for token in node.child_tokens().filter(|t| t.kind() == URL) {
            let text = String::from_utf8_lossy(token.text());
            let inner = text.get(4..text.len().saturating_sub(1)).unwrap_or("").trim().to_owned();
            out.push((node, inner));
        }
    }
    for function in cx.nodes_of(FUNCTION).filter(|f| function_name(*f) == "url") {
        if let Some(string) = function.child_tokens().find(|t| t.kind() == STRING) {
            let text = String::from_utf8_lossy(string.text());
            out.push((function, text.trim_matches(['"', '\'']).to_owned()));
        }
    }
    out
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = addresses(cx)
        .into_iter()
        .filter(|(_, url)| url.to_ascii_lowercase().replace(' ', "").starts_with("javascript:"))
        .collect();
    for (node, _) in found {
        cx.report(node, "the URL runs script").emit();
    }
}

//! A document type declaration that loads its DTD over plain `http://`. Parsers that
//! resolve it fetch the DTD from the network on every parse, which an attacker on the way
//! can replace (CWE-829), and it fails without network. A declaration with a public
//! identifier is left alone: XML catalogs resolve those to a local copy, and that is how
//! plists, SVG fonts and most Java descriptors are read.

use tx0_rule::Context;
use tx0_xml::kind::DOCTYPE;

declare!(
    RemoteDtd,
    "remote-dtd",
    Recommended,
    ["security", "cwe-829"],
    "the document type declaration loads its DTD over unencrypted HTTP"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let found: Vec<_> = (0..tree.tokens().len().min(64))
        .map(|i| tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0))))
        .filter(|t| t.kind() == DOCTYPE && loads_over_http(t.text()))
        .map(tx0_syntax::SyntaxToken::text_range)
        .collect();
    for range in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.start + 9),
            String::new(),
            "the DTD is fetched over unencrypted HTTP",
        )
        .emit();
    }
}

/// Whether a `SYSTEM` identifier of the external DTD is a plain `http://` URL. The internal
/// subset, from `[`, is not looked at.
fn loads_over_http(text: &[u8]) -> bool {
    let head = text.iter().position(|&b| b == b'[').map_or(text, |end| &text[..end]);
    !head.split(u8::is_ascii_whitespace).any(|word| word == b"PUBLIC")
        && head.windows(8).any(|w| w == b"\"http://" || w == b"'http://")
}

//! An XML declaration that names a single-byte encoding, such as ISO-8859-1 or
//! windows-1252, in a file whose bytes are UTF-8 with characters beyond ASCII. Parsers
//! follow the declaration and read every such character as two or three wrong ones.

use tx0_rule::Context;
use tx0_xml::kind::PI;

declare!(
    EncodingMismatch,
    "encoding-mismatch",
    Default,
    ["bug"],
    "the declared encoding differs from the encoding of the file"
);

/// The encoding named by the XML declaration at the start of the file, lowercase.
pub(crate) fn declared(cx: &Context<'_>) -> Option<(String, tx0_syntax::TextRange)> {
    let tree = cx.tree();
    let token = tree.token(tx0_syntax::TokenId(0));
    if token.kind() != PI || !token.text().starts_with(b"<?xml") {
        return None;
    }
    let text = String::from_utf8_lossy(token.text()).into_owned();
    let at = text.find("encoding")?;
    let rest = text[at + 8..].trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    let value = rest[1..].split(quote).next()?;
    Some((value.to_ascii_lowercase(), token.text_range()))
}

fn check(cx: &mut Context<'_>) {
    let Some((encoding, range)) = declared(cx) else { return };
    let single_byte = encoding.starts_with("iso-8859")
        || encoding.starts_with("windows-125")
        || encoding == "latin1"
        || encoding == "us-ascii"
        || encoding == "ascii"
        || encoding.starts_with("cp125");
    if single_byte && !cx.text().is_ascii() {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            format!(
                "the file is UTF-8 but declares `{encoding}`, so its non-ASCII characters are read wrongly"
            ),
        )
        .emit();
    }
}

//! A control character that XML 1.0 does not allow, such as U+0000 or U+001B, in text or
//! an attribute value. Parsers reject the document, even when it is written as a
//! character reference.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_xml::kind::{STRING, TEXT};

declare!(
    ControlCharacter,
    "control-character",
    Default,
    ["bug"],
    "text holds a control character that XML does not allow"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != TEXT && token.kind != STRING {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        if let Some(at) = token.text().iter().position(|&b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r')) {
            let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
            found.push(Span::new(start, start + 1));
        }
        let text = String::from_utf8_lossy(token.text());
        for (at, _) in text.match_indices("&#") {
            let rest = &text[at + 2..];
            let Some(end) = rest.find(';') else { continue };
            let digits = &rest[..end];
            let value = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => digits.parse().ok(),
            };
            let bad = value.is_some_and(|v| {
                v < 0x20 && !matches!(v, 0x9 | 0xA | 0xD)
                    || (0xD800..=0xDFFF).contains(&v)
                    || v > 0x10_FFFF
                    || v == 0xFFFE
                    || v == 0xFFFF
            });
            if bad {
                let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
                found.push(Span::new(start, start + u32::try_from(end + 3).unwrap_or(0)));
            }
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "XML 1.0 does not allow this character").emit();
    }
}

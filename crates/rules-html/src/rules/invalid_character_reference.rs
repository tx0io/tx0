//! A numeric character reference to a code point that cannot appear in a document: zero,
//! a surrogate such as `&#xD800;`, or a value beyond the last Unicode code point. Browsers
//! show the replacement character instead.

use tx0_diagnostics::Span;
use tx0_html::kind::{ATTR_VALUE, TEXT};
use tx0_rule::Context;

declare!(
    InvalidCharacterReference,
    "invalid-character-reference",
    Default,
    ["bug"],
    "a numeric character reference names a code point that cannot appear in a document"
);

/// The byte ranges of invalid numeric references in text.
fn invalid(text: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(offset) = text[at..].windows(2).position(|w| w == b"&#") {
        let start = at + offset;
        let mut i = start + 2;
        let hex = matches!(text.get(i), Some(b'x' | b'X'));
        if hex {
            i += 1;
        }
        let digits_start = i;
        while text.get(i).is_some_and(|b| if hex { b.is_ascii_hexdigit() } else { b.is_ascii_digit() }) {
            i += 1;
        }
        if i > digits_start && text.get(i) == Some(&b';') {
            let digits = std::str::from_utf8(&text[digits_start..i]).unwrap_or("");
            let value = u64::from_str_radix(digits, if hex { 16 } else { 10 }).unwrap_or(u64::MAX);
            if value == 0 || (0xD800..=0xDFFF).contains(&value) || value > 0x0010_FFFF {
                found.push((start, i + 1));
            }
        }
        at = i.max(start + 2);
    }
    found
}

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut spans = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != TEXT && token.kind != ATTR_VALUE {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        let base = token.text_range().start as usize;
        for (start, end) in invalid(token.text()) {
            spans.push((
                u32::try_from(base + start).unwrap_or(0),
                u32::try_from(base + end).unwrap_or(0),
                token,
            ));
        }
    }
    for (start, end, token) in spans {
        let symbol = crate::symbol(token.parent());
        cx.report_span(
            Span::new(start, end),
            symbol,
            "the reference names a code point that cannot appear in a document",
        )
        .emit();
    }
}

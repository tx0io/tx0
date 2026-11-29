//! A hex color with a number of digits other than 3, 4, 6 or 8, or with a letter that is
//! not a hex digit, such as `#ff00f` or `#ggg`. The browser drops the declaration.

use tx0_css::kind::{HASH, VALUE};
use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(
    InvalidHexColor,
    "invalid-hex-color",
    Recommended,
    ["bug"],
    "a hex color has the wrong number of digits or a letter that is not a digit"
);

fn check(cx: &mut Context<'_>) {
    let values: Vec<_> = cx.nodes_of(VALUE).collect();
    let mut found = Vec::new();
    for value in values {
        for token in value.tokens().filter(|t| t.kind() == HASH) {
            let digits = token.text().get(1..).unwrap_or_default();
            let valid = matches!(digits.len(), 3 | 4 | 6 | 8) && digits.iter().all(u8::is_ascii_hexdigit);
            if !valid {
                found.push((
                    token.text_range(),
                    String::from_utf8_lossy(token.text()).into_owned(),
                    crate::symbol(value),
                ));
            }
        }
    }
    for (range, text, symbol) in found {
        cx.report_span(Span::new(range.start, range.end), symbol, format!("`{text}` is not a hex color"))
            .emit();
    }
}

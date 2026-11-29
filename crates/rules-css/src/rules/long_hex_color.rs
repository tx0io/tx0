//! A six-digit hex color that has a three-digit form, as `#ffffff` for `#fff`.

use tx0_css::kind::{HASH, VALUE};
use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(
    LongHexColor,
    "long-hex-color",
    Strict,
    ["style"],
    "a hex color is written long where a short form exists"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for value in cx.nodes_of(VALUE) {
        for token in value.tokens().filter(|t| t.kind() == HASH) {
            let d = token.text().get(1..).unwrap_or_default().to_ascii_lowercase();
            if d.len() == 6
                && d.iter().all(u8::is_ascii_hexdigit)
                && d[0] == d[1]
                && d[2] == d[3]
                && d[4] == d[5]
            {
                let short = format!("#{}{}{}", d[0] as char, d[2] as char, d[4] as char);
                found.push((token.text_range(), short, crate::symbol(value)));
            }
        }
    }
    for (range, short, symbol) in found {
        cx.report_span(Span::new(range.start, range.end), symbol, format!("`{short}` is the same color"))
            .emit();
    }
}

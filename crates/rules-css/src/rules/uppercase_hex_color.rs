//! A hex color with uppercase letters, as `#FFF`. Lowercase is the usual convention, and
//! mixing both makes searching for a color harder.

use tx0_css::kind::{HASH, VALUE};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

declare!(UppercaseHexColor, "uppercase-hex-color", Strict, ["style"], "a hex color is written in uppercase");

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for value in cx.nodes_of(VALUE) {
        for token in value.tokens().filter(|t| t.kind() == HASH) {
            let digits = token.text().get(1..).unwrap_or_default();
            if digits.iter().all(u8::is_ascii_hexdigit) && digits.iter().any(u8::is_ascii_uppercase) {
                found.push((
                    token.text_range(),
                    String::from_utf8_lossy(token.text()).into_owned(),
                    crate::symbol(value),
                ));
            }
        }
    }
    for (range, text, symbol) in found {
        let lower = text.to_ascii_lowercase();
        cx.report_span(
            Span::new(range.start, range.end),
            symbol,
            format!("`{text}` is written in uppercase"),
        )
        .fix(
            Applicability::Safe,
            "write it in lowercase",
            vec![Edit { span: Span::new(range.start, range.end), replacement: lower }],
        )
        .emit();
    }
}

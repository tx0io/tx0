//! A `standalone` in the XML declaration with a value other than `yes` or `no`. Parsers
//! reject the declaration.

use tx0_rule::Context;
use tx0_xml::kind::PI;

declare!(
    InvalidStandalone,
    "invalid-standalone",
    Default,
    ["bug"],
    "the standalone declaration is neither yes nor no"
);

fn check(cx: &mut Context<'_>) {
    let token = cx.tree().token(tx0_syntax::TokenId(0));
    if token.kind() != PI || !token.text().starts_with(b"<?xml") {
        return;
    }
    let text = String::from_utf8_lossy(token.text()).into_owned();
    let Some(at) = text.find("standalone") else { return };
    let rest = text[at + 10..].trim_start().trim_start_matches('=').trim_start();
    let value: String = rest.chars().skip(1).take_while(|c| *c != '"' && *c != '\'').collect();
    if value != "yes" && value != "no" {
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            format!("`standalone` takes `yes` or `no`, not `{value}`"),
        )
        .emit();
    }
}

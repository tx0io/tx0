//! A doctype of HTML 4 or XHTML 1 rather than `<!DOCTYPE html>`. Some of them put
//! browsers in limited quirks mode, and all of them refer to standards that were replaced.

use tx0_html::kind::DOCTYPE;
use tx0_rule::Context;

declare!(
    LegacyDoctype,
    "legacy-doctype",
    Strict,
    ["style"],
    "a page declares a doctype of an old HTML version"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let Some(token) = (0..tree.tokens().len().min(16))
        .map(|i| tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0))))
        .find(|t| t.kind() == DOCTYPE)
    else {
        return;
    };
    let text = String::from_utf8_lossy(token.text()).to_ascii_lowercase();
    let words: Vec<&str> =
        text.trim_start_matches("<!").trim_end_matches('>').split_ascii_whitespace().collect();
    let modern = matches!(words.as_slice(), ["doctype", "html"])
        || matches!(
            words.as_slice(),
            ["doctype", "html", "system", "\"about:legacy-compat\"" | "'about:legacy-compat'"]
        );
    if !modern {
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            "the doctype is of an old HTML version; write `<!DOCTYPE html>`",
        )
        .emit();
    }
}

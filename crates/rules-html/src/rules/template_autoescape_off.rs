//! `{% autoescape off %}` in a Django template, or `{% autoescape false %}` in Jinja,
//! inserts every value up to `{% endautoescape %}` without escaping HTML, so a value that
//! holds markup, from a user or from data a user once entered, runs script in the page
//! (CWE-79). Values that are known to be safe HTML can be marked one by one instead.
//!
//! Reported is each such tag in an HTML file, except in files whose path names an email
//! (`email` or `mail`), where templates often render plain text.

use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(
    TemplateAutoescapeOff,
    "template-autoescape-off",
    Strict,
    ["security", "cwe-79"],
    "a template turns off the escaping of HTML for a block"
);

fn check(cx: &mut Context<'_>) {
    let path = cx.path().to_ascii_lowercase();
    if path.contains("mail") {
        return;
    }
    let text = cx.text();
    if !text.contains("autoescape") {
        return;
    }
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find("{%").map(|p| p + at) {
        let Some(close) = text[open + 2..].find("%}").map(|p| p + open + 2) else { break };
        at = close + 2;
        let words: Vec<&str> = text[open + 2..close].trim().trim_matches('-').split_whitespace().collect();
        if matches!(words.as_slice(), ["autoescape", "off" | "false"]) {
            found.push(Span::new(u32::try_from(open).unwrap_or(0), u32::try_from(close + 2).unwrap_or(0)));
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "values in this block are inserted without escaping HTML")
            .note("keep escaping on and mark single values that hold trusted HTML as safe")
            .emit();
    }
}

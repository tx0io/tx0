//! `{{ request.GET.q|safe }}` in a Django or Jinja template: `safe` turns off the
//! escaping of the value, and the value comes straight from the request, so a link with
//! `?q=<script>...</script>` runs script in the page of whoever follows it (CWE-79).
//!
//! Reported is a variable tag whose expression reads `request.GET`, `request.POST`,
//! `request.COOKIES`, `request.META`, `request.headers`, `request.body`, `request.path`,
//! `request.get_full_path`, or Flask's `request.args`, `request.form`, `request.values`,
//! `request.cookies` and `request.url`, and whose filters include `safe` without an
//! escaping filter before it.

use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(
    TemplateRequestValueSafe,
    "template-request-value-safe",
    Strict,
    ["security", "cwe-79"],
    "a template marks a value from the request as safe, so it is inserted without escaping"
);

const SOURCES: [&str; 15] = [
    "GET",
    "POST",
    "COOKIES",
    "META",
    "headers",
    "body",
    "path",
    "path_info",
    "get_full_path",
    "args",
    "form",
    "values",
    "cookies",
    "url",
    "full_path",
];

const ESCAPING: [&str; 5] = ["escape", "force_escape", "e", "urlencode", "escapejs"];

fn check(cx: &mut Context<'_>) {
    let text = cx.text();
    if !text.contains("request.") || !text.contains("safe") {
        return;
    }
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find("{{").map(|p| p + at) {
        let Some(close) = text[open + 2..].find("}}").map(|p| p + open + 2) else { break };
        at = close + 2;
        let inner = &text[open + 2..close];
        if inner.contains('\n') || !unsafe_request_value(inner) {
            continue;
        }
        found.push(Span::new(u32::try_from(open).unwrap_or(0), u32::try_from(close + 2).unwrap_or(0)));
    }
    for span in found {
        cx.report_span(
            span,
            String::new(),
            "a value from the request is marked safe, so it is inserted without escaping",
        )
        .note("drop `safe`; the template escapes the value by default")
        .emit();
    }
}

/// Whether the expression of a variable tag reads the request and marks it safe.
fn unsafe_request_value(inner: &str) -> bool {
    let mut parts = inner.split('|').map(str::trim);
    let Some(expr) = parts.next() else { return false };
    let Some(rest) = expr.strip_prefix("request.") else { return false };
    let attribute: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if !SOURCES.contains(&attribute.as_str()) {
        return false;
    }
    for filter in parts {
        let name: String = filter.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if ESCAPING.contains(&name.as_str()) {
            return false;
        }
        if name == "safe" {
            return true;
        }
    }
    false
}

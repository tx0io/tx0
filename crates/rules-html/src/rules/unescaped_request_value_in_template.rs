//! `<p th:utext="${param.q}">` writes a request parameter into the page without escaping
//! it. Thymeleaf's `th:utext`, and `[(...)]` in text, leave markup as it is, so a link with
//! `?q=<script>...</script>` runs a script in the page of whoever follows it (CWE-79).
//! `th:text` and `[[...]]` escape.
//!
//! Reported is `th:utext` or `data-th-utext`, and the inline form `[( )]`, whose expression
//! reads the request: `param`, `#request.getParameter`, `#request.getHeader`,
//! `#httpServletRequest` and the like.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    UnescapedRequestValueInTemplate,
    "unescaped-request-value-in-template",
    Strict,
    ["security", "cwe-79"],
    "a Thymeleaf template writes a value from the request into the page without escaping it"
);

/// Whether a Thymeleaf expression reads the request.
fn reads_request(expression: &str) -> bool {
    let compact: String = expression.chars().filter(|c| !c.is_whitespace()).collect();
    let starts = |i: usize| {
        i == 0 || !compact.as_bytes()[i - 1].is_ascii_alphanumeric() && compact.as_bytes()[i - 1] != b'.'
    };
    let param =
        compact.match_indices("param.").chain(compact.match_indices("param[")).any(|(i, _)| starts(i));
    param
        || [
            "#request.getParameter",
            "#request.getHeader",
            "#request.getQueryString",
            "#httpServletRequest.getParameter",
            "#httpServletRequest.getHeader",
        ]
        .iter()
        .any(|r| compact.contains(r))
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    let mut found = Vec::new();
    for element in &doc.elements {
        for name in ["th:utext", "data-th-utext"] {
            if let Some(attr) = element.attr(name)
                && attr.value.as_deref().is_some_and(reads_request)
            {
                found.push(doc.attr_node(attr));
            }
        }
    }
    for node in found {
        cx.report(node, "a value from the request is written into the page without escaping")
            .note("use `th:text`, which escapes markup")
            .emit();
    }
    // The inline form in text: `[(${param.q})]`.
    let text = cx.text();
    let mut inline = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find("[(") {
        let start = at + i;
        let Some(len) = text[start..].find(")]") else { break };
        if reads_request(&text[start + 2..start + len]) && text[start..start + len].contains("${") {
            inline.push((start, start + len));
        }
        at = start + 2;
    }
    for (start, _) in inline {
        let node = cx.tree().token_at_offset(u32::try_from(start).unwrap_or(0)).parent();
        cx.report(node, "a value from the request is written into the page without escaping")
            .note("use `[[...]]`, which escapes markup")
            .emit();
    }
}

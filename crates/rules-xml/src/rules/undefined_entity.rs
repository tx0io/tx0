//! A reference to an entity that is neither one of the five XML defines, `&lt;`, `&gt;`,
//! `&amp;`, `&quot;` and `&apos;`, nor declared in the document type declaration, such as
//! `&nbsp;` in plain XML. Parsers reject the document. Documents that load an external
//! DTD, which may declare it, are left alone.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_xml::kind::{DOCTYPE, STRING, TEXT};

declare!(
    UndefinedEntity,
    "undefined-entity",
    Default,
    ["bug"],
    "a reference names an entity that is not defined"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let tree = cx.tree();
    let doctype = (0..tree.tokens().len())
        .map(|i| tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0))))
        .find(|t| t.kind() == DOCTYPE)
        .map(|t| String::from_utf8_lossy(t.text()).into_owned());
    if doctype.as_deref().is_some_and(|d| d.contains("SYSTEM") || d.contains("PUBLIC")) {
        return;
    }
    let declared = |name: &str| {
        doctype.as_deref().is_some_and(|d| {
            d.contains(&format!("<!ENTITY {name} ")) || d.contains(&format!("<!ENTITY {name}\t"))
        })
    };
    let mut found = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != TEXT && token.kind != STRING {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        let text = String::from_utf8_lossy(token.text()).into_owned();
        for (at, _) in text.match_indices('&') {
            let Some(end) = text[at + 1..].find(';') else { continue };
            let name = &text[at + 1..at + 1 + end];
            if name.starts_with('#') || !crate::doc::name_like(name.as_bytes()) {
                continue;
            }
            if !matches!(name, "lt" | "gt" | "amp" | "quot" | "apos") && !declared(name) {
                let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
                found.push((Span::new(start, start + u32::try_from(end + 2).unwrap_or(0)), name.to_owned()));
            }
        }
    }
    for (span, name) in found {
        cx.report_span(span, String::new(), format!("the entity `&{name};` is not defined")).emit();
    }
}

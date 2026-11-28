//! A color property set to a word that is not a color, such as `color: bleu` or
//! `background-color: grey-blue`. The browser drops the declaration.

use tx0_css::kind::{DECLARATION, IDENT};
use tx0_rule::Context;

use crate::data::{COLORS, listed};
use crate::syntax::{Decl, dialect};

declare!(
    UnknownColorName,
    "unknown-color-name",
    Recommended,
    ["bug"],
    "a color property is set to a name that is not a color"
);

const COLOR_PROPERTIES: &[&str] = &[
    "color",
    "background-color",
    "border-color",
    "border-top-color",
    "border-right-color",
    "border-bottom-color",
    "border-left-color",
    "outline-color",
    "text-decoration-color",
    "caret-color",
    "column-rule-color",
    "fill",
    "stroke",
    "stop-color",
    "flood-color",
    "lighting-color",
    "accent-color",
];

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let decls: Vec<_> = cx.nodes_of(DECLARATION).filter_map(Decl::of).collect();
    for decl in decls {
        if !COLOR_PROPERTIES.contains(&decl.name().as_str()) || decl.dynamic(dialect) {
            continue;
        }
        let parts = decl.parts();
        let [part] = parts.as_slice() else { continue };
        let Some(token) = part.into_token().filter(|t| t.kind() == IDENT) else { continue };
        let word = String::from_utf8_lossy(token.text()).to_ascii_lowercase();
        if listed(COLORS, &word)
            || word.starts_with("--")
            || (word == "context-fill" || word == "context-stroke")
        {
            continue;
        }
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            crate::symbol(decl.node),
            format!("`{word}` is not a color"),
        )
        .emit();
    }
}

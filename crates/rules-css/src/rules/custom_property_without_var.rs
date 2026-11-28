//! A custom property used as a value without `var()`, as `color: --primary`. The value is
//! an unknown word, and the declaration is dropped.

use tx0_css::kind::{DECLARATION, IDENT};
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    CustomPropertyWithoutVar,
    "custom-property-without-var",
    Recommended,
    ["bug"],
    "a custom property is used as a value without var()"
);

/// Properties whose values are names that may start with two dashes.
const NAMES: &[&str] = &[
    "transition",
    "transition-property",
    "will-change",
    "view-transition-name",
    "view-transition-class",
    "anchor-name",
    "position-anchor",
    "anchor-scope",
    "container",
    "container-name",
    "timeline-scope",
    "scroll-timeline",
    "scroll-timeline-name",
    "view-timeline",
    "view-timeline-name",
    "animation",
    "animation-name",
    "animation-timeline",
    "position-try",
    "position-try-fallbacks",
    "font-palette",
    "counter-reset",
    "counter-increment",
    "counter-set",
    "list-style-type",
    "list-style",
    "font-family",
];

fn check(cx: &mut Context<'_>) {
    let decls: Vec<_> = cx.nodes_of(DECLARATION).filter_map(Decl::of).collect();
    for decl in decls {
        let name = decl.name();
        if name.is_empty() || name.starts_with("--") || decl.is_variable() || NAMES.contains(&name.as_str()) {
            continue;
        }
        for part in decl.parts() {
            if let Some(token) =
                part.into_token().filter(|t| t.kind() == IDENT && t.text().starts_with(b"--"))
            {
                let word = String::from_utf8_lossy(token.text()).into_owned();
                let range = token.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(decl.node),
                    format!("`{word}` is read as a word; write `var({word})`"),
                )
                .emit();
            }
        }
    }
}

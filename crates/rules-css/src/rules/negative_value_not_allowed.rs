//! A negative value for a property that does not take one, such as `padding: -5px` or
//! `width: -10px`. The declaration is dropped.

use tx0_css::kind::{DECLARATION, DIMENSION, NUMBER, PERCENTAGE};
use tx0_rule::Context;

use crate::syntax::{Decl, number};

declare!(
    NegativeValueNotAllowed,
    "negative-value-not-allowed",
    Default,
    ["bug"],
    "a property that takes no negative values is set to one"
);

const NON_NEGATIVE: &[&str] = &[
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-inline",
    "padding-block",
    "padding-inline-start",
    "padding-inline-end",
    "padding-block-start",
    "padding-block-end",
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
    "border-width",
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
    "font-size",
    "line-height",
    "border-radius",
    "column-width",
    "column-count",
    "gap",
    "row-gap",
    "column-gap",
    "flex-grow",
    "flex-shrink",
    "outline-width",
    "opacity",
    "inline-size",
    "block-size",
    "tab-size",
];

fn check(cx: &mut Context<'_>) {
    let decls: Vec<_> = cx.nodes_of(DECLARATION).filter_map(Decl::of).collect();
    for decl in decls {
        let name = decl.name();
        if !NON_NEGATIVE.contains(&name.as_str()) {
            continue;
        }
        for part in decl.parts() {
            let Some(token) = part.into_token() else { continue };
            if ![NUMBER, DIMENSION, PERCENTAGE].contains(&token.kind()) {
                continue;
            }
            if number(token).is_some_and(|(n, _)| n < 0.0) {
                let range = token.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(decl.node),
                    format!("`{name}` cannot be negative; the declaration is dropped"),
                )
                .emit();
                break;
            }
        }
    }
}

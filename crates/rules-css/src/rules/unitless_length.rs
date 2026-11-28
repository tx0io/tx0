//! A length property set to a number without a unit, as `width: 100`. Only zero may go
//! without a unit; outside quirks mode the declaration is dropped.

use tx0_css::kind::{DECLARATION, NUMBER};
use tx0_rule::Context;

use crate::syntax::{Decl, enclosing_at_rule, number};

declare!(UnitlessLength, "unitless-length", Default, ["bug"], "a length is given as a number without a unit");

const LENGTHS: &[&str] = &[
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
    "margin",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "top",
    "right",
    "bottom",
    "left",
    "font-size",
    "border-width",
    "border-radius",
    "gap",
    "row-gap",
    "column-gap",
    "letter-spacing",
    "word-spacing",
    "text-indent",
    "outline-width",
    "outline-offset",
    "inset",
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
];

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| LENGTHS.contains(&d.name().as_str()) && enclosing_at_rule(d.node).as_deref() != Some("page"))
        .filter(|d| matches!(d.parts().as_slice(), [p] if p.into_token().is_some_and(|t| t.kind() == NUMBER && number(t).is_some_and(|(n, _)| n != 0.0))))
        .collect();
    for decl in found {
        cx.report(decl.node, format!("`{}` needs a unit; a bare number is dropped", decl.name())).emit();
    }
}

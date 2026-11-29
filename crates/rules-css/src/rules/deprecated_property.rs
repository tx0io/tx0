//! A property that CSS replaced, such as `clip`, `page-break-before` or `grid-gap`.
//! Browsers keep reading most of them as aliases, but new code uses the replacement.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    DeprecatedProperty,
    "deprecated-property",
    Strict,
    ["maintainability"],
    "a declaration uses a property that CSS replaced"
);

const REPLACED: &[(&str, &str)] = &[
    ("clip", "clip-path"),
    ("page-break-before", "break-before"),
    ("page-break-after", "break-after"),
    ("page-break-inside", "break-inside"),
    ("grid-gap", "gap"),
    ("grid-row-gap", "row-gap"),
    ("grid-column-gap", "column-gap"),
    ("word-wrap", "overflow-wrap"),
    ("ime-mode", "inputmode in HTML"),
    ("color-adjust", "print-color-adjust"),
];

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter_map(|d| {
            let name = d.name();
            REPLACED.iter().find(|(old, _)| *old == name).map(|(old, new)| (d, *old, *new))
        })
        .collect();
    for (decl, old, new) in found {
        cx.report(decl.property, format!("`{old}` was replaced by `{new}`")).emit();
    }
}

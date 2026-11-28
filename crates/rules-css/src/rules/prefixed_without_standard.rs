//! A vendor-prefixed property without the standard property in the same block, such as
//! `-webkit-transition` alone. Browsers that dropped the prefix ignore the declaration.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::data::{PROPERTIES, listed, unprefixed};
use crate::syntax::declarations;

declare!(
    PrefixedWithoutStandard,
    "prefixed-without-standard",
    Recommended,
    ["bug"],
    "a vendor-prefixed property has no standard property beside it"
);

/// Prefixed properties whose standard form differs from the prefixed one in what it
/// does, or that have no standard form, so that the pair is not expected.
const OWN: &[&str] = &[
    "appearance",
    "box-orient",
    "box-pack",
    "box-align",
    "box-flex",
    "box-ordinal-group",
    "box-direction",
    "line-clamp",
    "text-size-adjust",
    "font-smoothing",
    "tap-highlight-color",
    "overflow-scrolling",
    "text-fill-color",
    "text-stroke",
    "text-stroke-width",
    "text-stroke-color",
    "osx-font-smoothing",
    "user-drag",
    "touch-callout",
    "mask",
    "mask-image",
    "mask-size",
    "mask-position",
    "mask-repeat",
    "backface-visibility",
    "font-feature-settings",
    "print-color-adjust",
    "focus-ring-color",
];

fn check(cx: &mut Context<'_>) {
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    for block in blocks {
        let names: Vec<String> = declarations(block).map(|d| d.name()).collect();
        for decl in declarations(block) {
            let name = decl.name();
            let (bare, prefixed) = unprefixed(&name);
            if !prefixed
                || !listed(PROPERTIES, bare)
                || OWN.contains(&bare)
                || names.iter().any(|n| n == bare)
            {
                continue;
            }
            cx.report(
                decl.property,
                format!("`{name}` has no `{bare}` beside it for browsers without the prefix"),
            )
            .emit();
        }
    }
}

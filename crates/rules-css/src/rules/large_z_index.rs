//! A `z-index` above the parameter `max`, 1000 by default, such as `99999`. Huge values
//! are a sign of stacking contexts fought by escalation.

use tx0_css::kind::{DECLARATION, NUMBER};
use tx0_rule::Context;

use crate::syntax::{Decl, number};

declare!(
    LargeZIndex,
    "large-z-index",
    Strict,
    ["maintainability"],
    "a z-index is larger than the configured maximum",
    [("max", 1000, "the largest z-index allowed")]
);

fn check(cx: &mut Context<'_>) {
    #[allow(clippy::cast_precision_loss)]
    let max = cx.integer("max") as f64;
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| d.name() == "z-index")
        .filter_map(|d| match d.parts().as_slice() {
            [p] => p
                .into_token()
                .filter(|t| t.kind() == NUMBER)
                .and_then(number)
                .filter(|(n, _)| *n > max)
                .map(|_| d),
            _ => None,
        })
        .collect();
    for decl in found {
        cx.report(decl.node, format!("the `z-index` is above {max}")).emit();
    }
}

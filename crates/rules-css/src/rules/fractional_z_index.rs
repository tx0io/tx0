//! A `z-index` with a fraction, such as `1.5`. It takes integers only; the declaration is
//! dropped.

use tx0_css::kind::{DECLARATION, NUMBER};
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(FractionalZIndex, "fractional-z-index", Default, ["bug"], "a z-index is not an integer");

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| d.name() == "z-index")
        .filter(|d| matches!(d.parts().as_slice(), [p] if p.into_token().is_some_and(|t| t.kind() == NUMBER && t.text().contains(&b'.'))))
        .collect();
    for decl in found {
        cx.report(decl.node, "`z-index` takes integers only").emit();
    }
}

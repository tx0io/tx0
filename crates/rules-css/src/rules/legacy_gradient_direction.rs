//! A `linear-gradient()` whose direction is written the old way, as `top` instead of
//! `to bottom`. The standard function reads only `to` with a side or an angle; the
//! declaration is dropped, and where the old syntax is still read, it means the opposite
//! direction.

use tx0_css::kind::{FUNCTION, IDENT};
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(
    LegacyGradientDirection,
    "legacy-gradient-direction",
    Default,
    ["bug"],
    "a linear gradient gives its direction without to"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(FUNCTION)
        .filter(|f| matches!(function_name(*f).as_str(), "linear-gradient" | "repeating-linear-gradient"))
        .filter(|f| {
            f.elements().nth(2).and_then(tx0_syntax::Element::into_token).is_some_and(|t| {
                t.kind() == IDENT
                    && matches!(
                        t.text().to_ascii_lowercase().as_slice(),
                        b"top" | b"bottom" | b"left" | b"right"
                    )
            })
        })
        .collect();
    for function in found {
        cx.report(function, "the direction needs `to`, as in `to bottom`; the old form is not read").emit();
    }
}

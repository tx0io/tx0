//! A duration or delay without a unit, as `transition-duration: 300`. Times need `s` or
//! `ms`; the declaration is dropped.

use tx0_css::kind::{DECLARATION, NUMBER};
use tx0_rule::Context;

use crate::syntax::{Decl, dialect, number};

declare!(UnitlessTime, "unitless-time", Default, ["bug"], "a duration or delay has no unit");

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| {
            matches!(
                d.name().as_str(),
                "transition-duration" | "transition-delay" | "animation-duration" | "animation-delay"
            )
        })
        .filter(|d| !d.dynamic(dialect(cx)))
        .filter(|d| {
            d.parts()
                .iter()
                .filter_map(|p| p.into_token())
                .any(|t| t.kind() == NUMBER && number(t).is_some_and(|(n, _)| n != 0.0))
        })
        .collect();
    for decl in found {
        cx.report(decl.node, format!("`{}` needs a unit such as `ms` or `s`", decl.name())).emit();
    }
}

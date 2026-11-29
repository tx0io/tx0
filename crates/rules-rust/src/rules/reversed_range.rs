use tx0_rule::Context;
use tx0_rust::kind::RANGE_EXPR;

use crate::syntax::int_value;
use crate::syntax::one_line_cut;

declare! {
    /// `10..0` is empty: a range counts up, and one whose start is past its end yields
    /// nothing, so a loop over it never runs and a slice with it panics. Counting down is
    /// `(0..10).rev()`.
    ReversedRange, "reversed-range", Default, Warning, ["bug"],
    "a range of literals starts after it ends, so it is empty"
}

impl ReversedRange {
    fn run(cx: &mut Context<'_>) {
        for range in cx.nodes_of(RANGE_EXPR) {
            let mut children = range.children();
            let (Some(start), Some(end)) = (children.next(), children.next()) else { continue };
            let (Some(a), Some(b)) = (int_value(start), int_value(end)) else { continue };
            if a > b {
                let text = one_line_cut(cx, range);
                cx.report(range, format!("`{text}` is empty, since it starts after it ends"))
                    .note(format!("`({b}..{a}).rev()` counts down"))
                    .emit();
            }
        }
    }
}

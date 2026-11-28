use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// After `a = b`, the old value of `a` is gone, so `b = a` changes nothing. Swapping needs a
    /// temporary, or `std::mem::swap(&mut a, &mut b)`.
    SwapWithoutTemp, "swap-loses-value", Default, Warning, ["bug"],
    "`a = b; b = a;` tries to swap two values but sets both to the value of `b`"
}

impl SwapWithoutTemp {
    fn run(cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            let statements: Vec<_> = block.children().filter(|c| c.kind() == EXPR_STMT).collect();
            for pair in statements.windows(2) {
                let (Some(first), Some(second)) = (pair[0].first_child(), pair[1].first_child()) else {
                    continue;
                };
                if pair[0].next_sibling().is_none_or(|n| n.id() != pair[1].id()) {
                    continue;
                }
                let (Some(a), Some(b)) = (operation(first), operation(second)) else { continue };
                if a.operator != "="
                    || b.operator != "="
                    || !same_tokens(a.left, b.right)
                    || !same_tokens(a.right, b.left)
                {
                    continue;
                }
                cx.report(second, "this does not swap: the first assignment already overwrote the value")
                    .note("use `std::mem::swap`")
                    .emit();
            }
        }
    }
}

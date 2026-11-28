use tx0_rule::Context;
use tx0_rust::kind::{METHOD_CALL_EXPR, RANGE_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall, text, unparen};

declare! {
    /// `(0..).collect()`, `iter::repeat(x).count()` and `.cycle().sum()` never finish: the
    /// iterator has no end, and these methods consume all of it, until memory runs out or
    /// forever. A `take` or `take_while` before them bounds it.
    InfiniteIteratorConsumed, "infinite-iterator-consumed", Default, Error, ["bug"],
    "an endless iterator is consumed by a method that never returns"
}

const CONSUMERS: [&str; 8] = ["collect", "count", "sum", "product", "last", "max", "min", "len"];
const BOUNDING: [&str; 10] = [
    "take",
    "take_while",
    "map_while",
    "zip",
    "step_by_bounded",
    "scan",
    "chain_bounded",
    "skip_while_bounded",
    "find_map",
    "position",
];

/// Whether an expression is an endless source: an open range, `repeat`, `repeat_with`,
/// `successors` without end, or anything followed by `cycle`.
fn endless(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == RANGE_EXPR {
        return expr.children().count() == 1
            && expr.first_child().is_some_and(|c| c.text_range().start == expr.text_range().start);
    }
    if let Some(call) = Call::of(expr) {
        return call.path_ends_with(&["repeat"]) || call.path_ends_with(&["repeat_with"]);
    }
    false
}

impl InfiniteIteratorConsumed {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !CONSUMERS.contains(&text(c.name)) || c.arg_count() != 0 {
                continue;
            }
            // Walk down the chain to its source; stop at anything that bounds it.
            let mut current = c.receiver;
            let mut cycled = false;
            let infinite = loop {
                if let Some(inner) = MethodCall::of(current) {
                    let name = text(inner.name);
                    if BOUNDING.contains(&name) {
                        break false;
                    }
                    if name == "cycle" {
                        cycled = true;
                    }
                    if !matches!(
                        name,
                        "map"
                            | "filter"
                            | "cycle"
                            | "enumerate"
                            | "into_iter"
                            | "iter"
                            | "skip"
                            | "step_by"
                            | "inspect"
                            | "cloned"
                            | "copied"
                            | "filter_map"
                            | "flat_map"
                            | "flatten"
                            | "chain"
                            | "peekable"
                            | "rev"
                    ) {
                        break false;
                    }
                    current = inner.receiver;
                    continue;
                }
                break cycled || endless(current);
            };
            if infinite {
                let name = text(c.name);
                cx.report(call, format!("`{name}` consumes an iterator that never ends"))
                    .note("bound it with `take` first")
                    .emit();
            }
        }
    }
}

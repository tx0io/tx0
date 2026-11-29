use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Iterator adapters are lazy: `items.iter().map(|x| save(x));` builds an iterator and drops
    /// it without pulling a single element, so `save` is never called. A `for` loop or
    /// `for_each` runs the closure.
    LazyAdapterDropped, "lazy-iterator-dropped", Default, Warning, ["bug"],
    "an iterator adapter such as `map` or `filter` is called as a statement, so its closure never runs"
}

impl LazyAdapterDropped {
    fn run(cx: &mut Context<'_>) {
        for statement in cx.nodes_of(EXPR_STMT) {
            if statement.child_token(SEMICOLON).is_none() {
                continue;
            }
            let Some(expr) = statement.first_child() else { continue };
            let Some(call) = MethodCall::of(expr) else { continue };
            let name = text(call.name);
            if !ADAPTERS.contains(&name) || !from_iterator(call.receiver) {
                continue;
            }
            cx.report(expr, format!("the iterator from `{name}` is dropped without being consumed"))
                .note("use a `for` loop or `for_each` to run the closure")
                .emit();
        }
    }
}

const ADAPTERS: &[&str] = &[
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "inspect",
    "zip",
    "chain",
    "enumerate",
    "skip",
    "take",
    "rev",
    "cloned",
    "copied",
    "peekable",
    "step_by",
    "scan",
    "take_while",
    "skip_while",
    "map_while",
    "flatten",
];

/// Whether a receiver chain starts from a method that makes an iterator.
fn from_iterator(mut node: tx0_syntax::SyntaxNode<'_>) -> bool {
    for _ in 0..16 {
        let Some(call) = MethodCall::of(node) else { return false };
        let name = text(call.name);
        if matches!(
            name,
            "iter"
                | "iter_mut"
                | "into_iter"
                | "chars"
                | "bytes"
                | "lines"
                | "keys"
                | "values"
                | "values_mut"
                | "drain"
                | "split_whitespace"
                | "windows"
                | "chunks"
                | "char_indices"
        ) {
            return true;
        }
        if !ADAPTERS.contains(&name) {
            return false;
        }
        node = call.receiver;
    }
    false
}

use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Since Rust 1.70 and 1.82, `is_some_and` and `is_none_or` name these checks.
    MapOrBool, "map-or-with-bool", Strict, Warning, ["style"],
    "`map_or(false, f)` or `map_or(true, f)` spells out `is_some_and(f)` or `is_none_or(f)`"
}

impl MapOrBool {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("map_or") || c.arg_count() != 2 {
                continue;
            }
            let better = match c.arguments().next().and_then(bool_literal) {
                Some(false) => "is_some_and",
                Some(true) => "is_none_or",
                None => continue,
            };
            cx.report(call, format!("`{better}` says this by name")).emit();
        }
    }
}

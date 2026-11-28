use tx0_rule::Context;
use tx0_rust::kind::{FN, GENERIC_ARGS, PATH, PATH_TYPE, RET_TYPE, TUPLE_TYPE, TYPE_ARG, VISIBILITY};

use crate::syntax::{item_name, path_text};

declare! {
    /// A public function returning `Result<T, ()>` tells its callers that something failed
    /// but not what. `()` also does not implement `std::error::Error`, so `?` cannot pass it
    /// on in most error types. An error type, even a small one, carries the cause.
    UnitErrorType, "unit-error-type", Strict, Note, ["smell"],
    "a public function returns a `Result` whose error type is `()`"
}

impl UnitErrorType {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            if function.child(VISIBILITY).is_none_or(|v| v.text() != b"pub") {
                continue;
            }
            let Some(ty) = function.child(RET_TYPE).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            if ty.kind() != PATH_TYPE || path_text(ty) != "Result" {
                continue;
            }
            let Some(args) = ty.child(PATH).and_then(|p| p.child(GENERIC_ARGS)) else { continue };
            let types: Vec<_> = args.children().filter(|a| a.kind() == TYPE_ARG).collect();
            let unit = types
                .get(1)
                .and_then(|t| t.first_child())
                .is_some_and(|t| t.kind() == TUPLE_TYPE && t.first_child().is_none());
            if types.len() == 2 && unit {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    ty,
                    format!("`{name}` returns `()` as its error, which says nothing about the failure"),
                )
                .emit();
            }
        }
    }
}

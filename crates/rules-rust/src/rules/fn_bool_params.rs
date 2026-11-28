use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `connect(true, false, true)` cannot be read without the signature. Two-state enums or a
    /// settings struct name each choice at the call.
    FnBoolParams, "many-bool-parameters", Strict, Warning, ["maintainability"],
    "a function takes three or more `bool` parameters, which callers pass as unnamed `true` and `false`"
}

impl FnBoolParams {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            let Some(params) = function.child(PARAM_LIST) else { continue };
            let bools = params
                .children()
                .filter(|p| {
                    p.kind() == PARAM
                        && p.children()
                            .last()
                            .is_some_and(|t| t.kind() == PATH_TYPE && path_text(t) == "bool")
                })
                .count();
            if bools >= 3 {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    format!("`{name}` takes {bools} `bool` parameters"),
                )
                .emit();
            }
        }
    }
}

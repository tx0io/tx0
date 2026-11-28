use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Box<dyn Error>` is convenient in applications, but a library that returns it leaves
    /// callers no way to tell its failures apart without downcasting. An error enum of the
    /// library's own keeps that possible.
    BoxedErrorPublic, "boxed-error-in-public-api", Strict, Warning, ["maintainability"],
    "a public function of a library returns `Box<dyn Error>`, which its callers cannot match on"
}

impl BoxedErrorPublic {
    fn run(cx: &mut Context<'_>) {
        if !library_file(cx.path()) {
            return;
        }
        for function in cx.nodes_of(FN) {
            if function.child(VISIBILITY).is_none_or(|v| cx.text_of(v) != "pub") || in_test(cx, function) {
                continue;
            }
            let Some(ret) = function.child(RET_TYPE) else { continue };
            let written = cx.text_of(ret);
            if written.contains("Box<dyn Error") || written.contains("Box<dyn std::error::Error") {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    format!("`{name}` returns `Box<dyn Error>`, which callers cannot match on"),
                )
                .emit();
            }
        }
    }
}

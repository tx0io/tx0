use tx0_rule::Context;
use tx0_rust::kind::CALL_EXPR;

use crate::syntax::{Call, in_test, library_file};

declare! {
    /// `std::process::exit` ends the whole program at once: no destructors run, buffers are
    /// not flushed, and the caller gets no chance to handle the failure. In library code an
    /// error belongs in the return value.
    ExitInLibrary, "exit-in-library", Recommended, Warning, ["smell"],
    "library code calls `std::process::exit`"
}

impl ExitInLibrary {
    fn run(cx: &mut Context<'_>) {
        if !library_file(cx.path()) {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if c.path_ends_with(&["process", "exit"]) && !in_test(cx, call) {
                cx.report(call, "`process::exit` ends the program without running destructors")
                    .note("return an error and let the program decide")
                    .emit();
            }
        }
    }
}

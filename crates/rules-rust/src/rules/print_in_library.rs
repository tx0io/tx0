use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{in_test, library_file, macro_name};

declare! {
    /// `println!` and `eprintln!` in a library write to a terminal the library does not own.
    /// Returning the information, or logging through a facade the application configures,
    /// leaves the decision to the program. Entry points, examples, build scripts and tests
    /// are not library code.
    PrintInLibrary, "print-in-library", Strict, Note, ["smell"],
    "library code prints to standard output or standard error"
}

impl PrintInLibrary {
    fn run(cx: &mut Context<'_>) {
        if !library_file(cx.path()) {
            return;
        }
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if matches!(name, "println" | "print" | "eprintln" | "eprint") && !in_test(cx, call) {
                cx.report(call, format!("`{name}!` writes to the terminal from library code")).emit();
            }
        }
    }
}

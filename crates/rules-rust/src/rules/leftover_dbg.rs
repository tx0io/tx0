use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{in_test, macro_args, macro_name};

declare! {
    /// `dbg!` prints its argument with file and line to standard error. It is meant for a
    /// moment of debugging; left in, it writes to the terminal of every user.
    LeftoverDbg, "leftover-dbg", Recommended, Warning, ["smell"],
    "a `dbg!` invocation is left in the code"
}

impl LeftoverDbg {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            if macro_name(call) != Some("dbg") || in_test(cx, call) {
                continue;
            }
            let edit = macro_args(call).and_then(|args| match args.as_slice() {
                [only] => Some(replace(call, cx.text_of(*only))),
                _ => None,
            });
            let mut report = cx.report(call, "`dbg!` prints to standard error");
            if let Some(edit) = edit {
                report = report.fix(Applicability::Unsafe, "keep only the argument", vec![edit]);
            }
            report.emit();
        }
    }
}

use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{bool_literal, macro_args, macro_name};

declare! {
    /// `assert_eq!(ready, true)` is `assert!(ready)`, and `assert_eq!(ready, false)` is
    /// `assert!(!ready)`. The plain form reads better and fails with the same information.
    BoolAssertComparison, "bool-assert-comparison", Strict, Note, ["style"],
    "`assert_eq!` or `assert_ne!` compares with a boolean literal"
}

impl BoolAssertComparison {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if !matches!(name, "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne") {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let [left, right, ..] = args.as_slice() else { continue };
            if bool_literal(*left).is_some() != bool_literal(*right).is_some() {
                let plain = name.replace("_eq", "").replace("_ne", "");
                cx.report(call, format!("`{plain}!` says this without the literal")).emit();
            }
        }
    }
}

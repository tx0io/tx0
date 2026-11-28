use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{macro_args, macro_name, string_literal};

declare! {
    /// `format!("text")` with nothing to format is `"text".to_string()`, which says that no
    /// formatting happens.
    UselessFormat, "useless-format", Strict, Note, ["style"],
    "`format!` is called with a literal and no arguments"
}

impl UselessFormat {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            if macro_name(call) != Some("format") {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let [template] = args.as_slice() else { continue };
            if string_literal(*template).is_some_and(|t| !t.contains('{') && !t.contains('}')) {
                cx.report(call, "`format!` without arguments is `.to_string()` on the literal").emit();
            }
        }
    }
}

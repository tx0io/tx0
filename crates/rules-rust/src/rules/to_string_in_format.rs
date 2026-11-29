use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::one_line_cut;
use crate::syntax::{MethodCall, macro_args, macro_name, unparen};

declare! {
    /// `format!("{}", x.to_string())` builds a `String` only for the formatting machinery
    /// to copy it; `format!("{}", x)` formats `x` directly.
    ToStringInFormat, "to-string-in-format", Strict, Note, ["performance"],
    "an argument of a formatting macro is converted with `to_string()` first"
}

const FORMATTING: [&str; 8] =
    ["format", "print", "println", "eprint", "eprintln", "write", "writeln", "panic"];

impl ToStringInFormat {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if !FORMATTING.contains(&name) {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let skip = usize::from(name == "write" || name == "writeln") + 1;
            for arg in args.iter().skip(skip) {
                let Some(c) = MethodCall::of(unparen(*arg)) else { continue };
                if c.named("to_string") && c.arg_count() == 0 {
                    let text = one_line_cut(cx, c.receiver);
                    cx.report(*arg, format!("`{text}` can be formatted directly, without `to_string()`"))
                        .emit();
                }
            }
        }
    }
}

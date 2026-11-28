use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `println!("{}", format!("{a}-{b}"))` makes a temporary `String`. The inner arguments can
    /// go into the outer format string directly.
    FormatInFormat, "format-inside-format", Recommended, Warning, ["performance"],
    "the argument of a formatting macro is built with `format!`, which allocates a string only to format it again"
}

impl FormatInFormat {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            let skip = match name {
                "println" | "print" | "eprintln" | "eprint" | "format" | "panic" => 1,
                "write" | "writeln" => 2,
                _ => continue,
            };
            let Some(args) = macro_args(call) else { continue };
            for arg in args.iter().skip(skip) {
                let inner = unparen(*arg);
                let inner =
                    if inner.kind() == REF_EXPR { inner.first_child().unwrap_or(inner) } else { inner };
                if inner.kind() == MACRO_CALL && macro_name(inner) == Some("format") {
                    cx.report(
                        inner,
                        format!("`format!` builds a string only for `{name}!` to format it again"),
                    )
                    .emit();
                }
            }
        }
    }
}

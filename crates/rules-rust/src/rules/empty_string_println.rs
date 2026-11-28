use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `println!()` and `writeln!(w)` end a line; an empty format string adds nothing.
    EmptyStringPrintln, "println-of-empty-string", Strict, Warning, ["style"],
    "`println!(\"\")` prints an empty string where `println!()` says it"
}

impl EmptyStringPrintln {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            let position = match name {
                "println" | "eprintln" => 0,
                "writeln" => 1,
                _ => continue,
            };
            let Some(args) = macro_args(call) else { continue };
            if args.len() != position + 1 || string_literal(args[position]) != Some("") {
                continue;
            }
            cx.report(call, format!("`{name}!` needs no empty string to end a line")).emit();
        }
    }
}

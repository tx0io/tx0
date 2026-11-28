use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `println!("{}: {}", "name", value)` formats a constant through a placeholder; writing
    /// `println!("name: {}", value)` says the same with less to read.
    PrintLiteralArgument, "literal-format-argument", Strict, Warning, ["style"],
    "a formatting macro is given a literal as an argument, which could be part of the format string"
}

impl PrintLiteralArgument {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            let skip = match name {
                "println" | "print" | "eprintln" | "eprint" | "format" | "panic" => 1,
                "write" | "writeln" => 2,
                _ => continue,
            };
            let Some(args) = macro_args(call) else { continue };
            if args.len() <= skip || !string_literal(args[skip - 1]).is_some_and(|t| t.contains("{}")) {
                continue;
            }
            for arg in &args[skip..] {
                if string_literal(*arg).is_some() {
                    cx.report(*arg, "this literal could be written into the format string").emit();
                }
            }
        }
    }
}

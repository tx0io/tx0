use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{macro_args, macro_name};

declare! {
    /// `print!("done\n")` and `write!(f, "done\n")` are `println!("done")` and
    /// `writeln!(f, "done")`, which end the line the same way on every platform's
    /// convention for Rust and say so by name. `println!("")` is `println!()`.
    NewlineInFormat, "newline-in-format", Strict, Note, ["style"],
    "a line ending is written by hand where the `ln` form of the macro does it"
}

impl NewlineInFormat {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            let Some(args) = macro_args(call) else { continue };
            let index = usize::from(matches!(name, "write" | "writeln"));
            let Some(template) = args.get(index) else { continue };
            let Some(token) = template.first_token() else { continue };
            let raw = String::from_utf8_lossy(token.text());
            let message = match name {
                "print" | "eprint" | "write" if raw.ends_with("\\n\"") && !raw.ends_with("\\n\\n\"") => {
                    format!("`{name}!` with a final `\\n` is `{name}ln!`")
                }
                "println" | "eprintln" | "writeln" if raw == "\"\"" && args.len() == index + 1 => {
                    format!("`{name}!` with an empty string is `{name}!()`")
                }
                _ => continue,
            };
            cx.report(call, message).emit();
        }
    }
}

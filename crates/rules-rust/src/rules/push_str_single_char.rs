use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `s.push(',')` appends a character; `s.push_str(",")` goes through the string path for the
    /// same result.
    PushStrSingleChar, "push-str-one-char", Strict, Warning, ["performance"],
    "`push_str` appends a one-character string literal, where `push` with a `char` does it directly"
}

impl PushStrSingleChar {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("push_str") || c.arg_count() != 1 {
                continue;
            }
            let Some(value) = c.arguments().next().and_then(string_literal) else { continue };
            if value.chars().count() == 1 && value != "'" {
                cx.report(call, format!("`push('{value}')` appends the character directly")).emit();
            }
        }
    }
}

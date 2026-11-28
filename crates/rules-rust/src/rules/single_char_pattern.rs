use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `s.split(",")` searches for a substring; `s.split(',')` compares characters, which is
    /// simpler and faster.
    SingleCharPattern, "one-char-string-pattern", Strict, Warning, ["performance"],
    "a string method is given a one-character string as pattern, where a `char` is faster"
}

impl SingleCharPattern {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            let name = text(c.name);
            if !matches!(
                name,
                "split"
                    | "rsplit"
                    | "splitn"
                    | "rsplitn"
                    | "split_terminator"
                    | "contains"
                    | "starts_with"
                    | "ends_with"
                    | "find"
                    | "rfind"
                    | "matches"
                    | "trim_start_matches"
                    | "trim_end_matches"
                    | "split_once"
                    | "rsplit_once"
                    | "replace"
            ) {
                continue;
            }
            let position = usize::from(matches!(name, "splitn" | "rsplitn"));
            let Some(pattern) = c.arguments().nth(position) else { continue };
            let Some(value) = string_literal(pattern) else { continue };
            if value.chars().count() != 1 || value == "'" {
                continue;
            }
            cx.report(pattern, format!("`'{value}'` as a `char` is a faster pattern")).emit();
        }
    }
}

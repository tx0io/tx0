use tx0_rule::Context;

use crate::syntax::{calls, int_value, string_value};

rule! {
    /// `explode('', $s)`, `str_split($s, 0)`, `array_chunk($a, 0)` or `random_int(10, 1)`:
    /// a literal argument outside what the function accepts makes PHP 8 throw a
    /// `ValueError` every time the line runs.
    InvalidLiteralArgument,
    "invalid-literal-argument",
    Default,
    Error,
    ["bug"],
    "a function is called with a literal argument it always rejects",
}

fn check(cx: &mut Context<'_>) {
    let names = [
        "explode(",
        "split(",
        "array_chunk(",
        "str_repeat(",
        "array_fill(",
        "rand(",
        "random_int(",
        "range(",
    ];
    if !names.iter().any(|n| cx.text().contains(n)) {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        if call.has_unusual_args() {
            continue;
        }
        let problem = match call.name() {
            "explode" => call
                .arg(0)
                .and_then(string_value)
                .is_some_and(|s| s.is_empty())
                .then_some("the separator is empty"),
            "str_split" | "mb_str_split" | "array_chunk" => {
                call.arg(1).and_then(int_value).is_some_and(|n| n < 1).then_some("the length is less than 1")
            }
            "str_repeat" => {
                call.arg(1).and_then(int_value).is_some_and(|n| n < 0).then_some("the count is negative")
            }
            "array_fill" => {
                call.arg(1).and_then(int_value).is_some_and(|n| n < 0).then_some("the count is negative")
            }
            "random_int" | "mt_rand" | "rand" => {
                match (call.arg(0).and_then(int_value), call.arg(1).and_then(int_value)) {
                    (Some(min), Some(max)) if min > max && call.name() != "rand" => {
                        Some("the minimum is greater than the maximum")
                    }
                    _ => None,
                }
            }
            "range" => call.arg(2).and_then(int_value).is_some_and(|n| n == 0).then_some("the step is 0"),
            _ => None,
        };
        if let Some(problem) = problem {
            found.push((call.node, call.name().to_owned(), problem));
        }
    }
    for (node, name, problem) in found {
        cx.report(node, format!("`{name}` always fails here: {problem}")).emit();
    }
}

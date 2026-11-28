use tx0_rule::Context;

use crate::syntax::{calls, int_value};

rule! {
    /// `mt_srand(42)`: seeding the generator with a constant makes every later `rand` and
    /// `mt_rand` result the same on every run, so values that should differ, such as
    /// shuffles, sampled ids or retry delays, repeat and can be predicted.
    ConstantRandomSeed,
    "constant-random-seed",
    Default,
    Error,
    ["security", "cwe-336"],
    "the random number generator is seeded with a constant",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("srand(") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "srand" | "mt_srand"))
        .filter(|c| c.arg(0).and_then(int_value).is_some())
        .map(|c| (c.node, c.name().to_owned()))
        .collect();
    for (node, name) in found {
        cx.report(node, format!("`{name}` is seeded with a constant, so the sequence repeats"))
            .note("leave seeding to PHP, or use `random_int` for values that must not be guessed")
            .emit();
    }
}

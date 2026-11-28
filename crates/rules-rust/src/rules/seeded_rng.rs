use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `StdRng::seed_from_u64(42)` and `from_seed([0; 32])` give a reproducible sequence, which
    /// is right for tests and simulations and wrong for anything an attacker should not guess.
    /// Test code is left out.
    SeededRng, "rng-seeded-with-constant", Default, Warning, ["security", "cwe-336"],
    "a random generator is seeded with a constant, so it produces the same numbers every run"
}

impl SeededRng {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let seeding = path.ends_with("::seed_from_u64") || path.ends_with("::from_seed");
            if !seeding || in_test(cx, call) {
                continue;
            }
            let Some(seed) = c.arguments().next() else { continue };
            let constant = int_value(seed).is_some()
                || seed.kind() == ARRAY_EXPR
                    && seed.descendants().all(|d| matches!(d.kind(), ARRAY_EXPR | LITERAL));
            if constant {
                cx.report(
                    call,
                    "the generator is seeded with a constant and repeats its numbers on every run",
                )
                .note("seed from the operating system, for example with `from_entropy` or `rand::rng()`")
                .emit();
            }
        }
    }
}

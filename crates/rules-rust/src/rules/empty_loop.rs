use tx0_rule::Context;
use tx0_rust::kind::{BLOCK, LOOP_EXPR};

use crate::syntax::block_items;

declare! {
    /// `loop {}` spins a core at full speed forever. To wait, block on something: a channel,
    /// a condition variable, `std::thread::park`, or a halt instruction in a kernel.
    EmptyLoop, "empty-loop", Recommended, Warning, ["bug", "performance"],
    "a `loop` has an empty body and spins forever"
}

impl EmptyLoop {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(LOOP_EXPR) {
            let Some(body) = expr.child(BLOCK) else { continue };
            let commented = body
                .tokens()
                .any(|t| t.leading_trivia().any(|p| p.class() == tx0_syntax::TriviaClass::Comment));
            if block_items(body).next().is_none() && !commented {
                cx.report(expr, "this empty `loop` spins forever").emit();
            }
        }
    }
}

use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// The environment is process-wide and not synchronized: another thread reading it, also
    /// inside the C library, can crash while it changes. Rust 2024 marks both functions
    /// `unsafe` for that reason. Passing settings explicitly, or `Command::env` for child
    /// processes, avoids the race. Test code is left out.
    EnvSetVar, "environment-changed-at-run-time", Recommended, Warning, ["concurrency", "cwe-362"],
    "`std::env::set_var` or `remove_var` changes the environment, which races with every other thread that reads it"
}

impl EnvSetVar {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let name = if ends_with(&path, &["env", "set_var"]) {
                "set_var"
            } else if ends_with(&path, &["env", "remove_var"]) {
                "remove_var"
            } else {
                continue;
            };
            if in_test(cx, call) {
                continue;
            }
            cx.report(
                call,
                format!("`{name}` changes the process environment while other threads may read it"),
            )
            .emit();
        }
    }
}

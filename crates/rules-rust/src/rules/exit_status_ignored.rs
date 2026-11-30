use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// `Command::status` and `Command::output` return `Ok` whenever the process could be
    /// run, also when it failed: the exit code is in the returned
    /// `ExitStatus`. Unwrapping the result with `?` and dropping the status treats a
    /// command that exited with an error as a success, and the program goes on with missing
    /// or partial results. Checking `status.success()` reports the failure.
    ///
    /// Reported where the unwrapped result is a statement of its own, outside tests.
    /// `let _ = ...` is taken as ignoring the status on purpose. `Child::wait` is left out:
    /// it is often called only to reap a process whose outcome does not matter.
    ExitStatusIgnored, "exit-status-ignored", Recommended, Warning, ["bug"],
    "a command is run and its exit status thrown away, so a failing command goes unnoticed"
}

impl ExitStatusIgnored {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("Command") || async_process_file(cx) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.arg_count() != 0 {
                continue;
            }
            let method = text(c.name);
            if !matches!(method, "status" | "output") || !is_command(cx, &scopes, c.receiver) {
                continue;
            }
            let outer = unwrapping_parent(call);
            if outer == call || outer.parent().is_none_or(|p| p.kind() != EXPR_STMT) || in_test(cx, call) {
                continue;
            }
            cx.report(
                call,
                format!("the exit status of `{method}` is thrown away, so a failure goes unnoticed"),
            )
            .note("check `status.success()` and report the failure")
            .emit();
        }
    }
}

use tx0_rule::Context;

use crate::syntax::{calls, plain_name};

rule! {
    /// `trigger_error('...', E_USER_ERROR)`: ending the script with a user error skips
    /// `finally` blocks and destructors and cannot be caught. PHP 8.4 deprecates the
    /// level for `trigger_error`; throwing an exception, or `exit` after a message, does
    /// what was meant.
    FatalUserError,
    "fatal-user-error",
    Recommended,
    Warning,
    ["maintainability"],
    "`trigger_error` is called with `E_USER_ERROR`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("E_USER_ERROR") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "trigger_error" | "user_error"))
        .filter(|c| c.arg(1).and_then(plain_name).is_some_and(|n| n == "e_user_error"))
        .map(|c| c.node)
        .collect();
    for node in found {
        cx.report(node, "`E_USER_ERROR` ends the script and is deprecated since PHP 8.4")
            .note("throw an exception instead")
            .emit();
    }
}

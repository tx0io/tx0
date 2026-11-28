use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// On Unix, `Permissions::set_readonly(false)` sets the write bit for the owner, the group
    /// and everyone else. To make a file writable for its owner only, set the mode with
    /// `PermissionsExt::set_mode`.
    ReadonlyFalse, "set-readonly-false", Recommended, Warning, ["security", "cwe-732"],
    "`set_readonly(false)` makes a file writable for every user on Unix"
}

impl ReadonlyFalse {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.named("set_readonly") && c.arguments().next().and_then(bool_literal) == Some(false) {
                cx.report(call, "`set_readonly(false)` makes the file writable for all users on Unix")
                    .note("set the mode with `PermissionsExt::set_mode` instead")
                    .emit();
            }
        }
    }
}

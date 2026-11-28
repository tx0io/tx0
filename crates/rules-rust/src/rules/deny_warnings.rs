use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Compilers add lints over time. With `deny(warnings)` written into the crate, users on a
    /// newer compiler get a build error for code that did not change. Denying warnings in CI
    /// with `RUSTFLAGS="-D warnings"` keeps the check without breaking downstream builds.
    DenyWarnings, "deny-warnings-in-source", Strict, Warning, ["maintainability"],
    "`#![deny(warnings)]` in the source makes the crate fail to build whenever a new compiler adds a warning"
}

impl DenyWarnings {
    fn run(cx: &mut Context<'_>) {
        for attr in cx.nodes_of(INNER_ATTR).chain(cx.nodes_of(ATTR)) {
            let name = path_text(attr);
            if (name == "deny" || name == "forbid")
                && attr.descendants().any(|d| d.kind() == TOKEN_TREE && cx.text_of(d).contains("warnings"))
            {
                cx.report(
                    attr,
                    format!("`{name}(warnings)` breaks the build whenever a new warning appears"),
                )
                .emit();
            }
        }
    }
}

use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `crypt($password)` with one argument: PHP 8 requires the salt and throws an
    /// `ArgumentCountError`; before, it made a weak hash with a random salt of an old
    /// scheme. `password_hash` chooses a strong scheme and salt.
    CryptWithoutSalt,
    "crypt-without-salt",
    Default,
    Error,
    ["bug", "security", "cwe-759"],
    "`crypt` is called without a salt",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("crypt(") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "crypt" && c.arg_count() == 1 && !c.has_unusual_args())
        .map(|c| c.node)
        .collect();
    for node in found {
        cx.report(node, "`crypt` without a salt fails on PHP 8")
            .note("hash passwords with `password_hash`")
            .emit();
    }
}

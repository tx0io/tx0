use tx0_rule::Context;

use crate::syntax::{calls, string_value};

rule! {
    /// `unserialize($data)` without `allowed_classes`: unserializing creates objects of
    /// any class the data names and runs their magic methods, which can be chained into
    /// running code when the data can be influenced, from a cookie, a cache or a
    /// database. Pass `['allowed_classes' => false]` or a list, or use `json_decode`.
    UnrestrictedUnserialize,
    "unrestricted-unserialize",
    Strict,
    Warning,
    ["security", "cwe-502"],
    "data is unserialized without limiting the classes it may create",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("unserialize(") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| {
            c.name() == "unserialize" && c.arg_count() == 1 && c.arg(0).and_then(string_value).is_none()
        })
        .map(|c| c.node)
        .collect();
    for node in found {
        cx.report(node, "any class named in the data can be created here")
            .note("pass `['allowed_classes' => false]` or a list of classes")
            .emit();
    }
}

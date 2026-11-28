use tx0_php::kind::{NEW_EXPR, THROW_EXPR};
use tx0_rule::Context;

use crate::syntax::plain_name;

rule! {
    /// `throw new Exception('not found')`: callers can only catch it together with every
    /// other exception, so they cannot react to this failure without catching all of
    /// them. A specific class, from the SPL such as `InvalidArgumentException` or of the
    /// application, can be caught on its own.
    ThrowGenericException,
    "throw-generic-exception",
    Strict,
    Warning,
    ["smell"],
    "a plain `Exception` or `Error` is thrown",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("throw new") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(THROW_EXPR)
        .filter_map(|t| t.first_child().filter(|n| n.kind() == NEW_EXPR))
        .filter_map(|n| Some((n, n.first_child().and_then(plain_name)?)))
        .filter(|(_, name)| matches!(name.as_str(), "exception" | "error"))
        .collect();
    for (new, _) in found {
        cx.report(new, "a plain exception can only be caught with all others")
            .note("throw a specific exception class")
            .emit();
    }
}

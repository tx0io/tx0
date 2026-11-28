use tx0_rule::Context;

use crate::syntax::{calls, plain_name};

rule! {
    /// `extract($data)`: every key of the array becomes a local variable and overwrites one
    /// of the same name, so the variables of the function depend on data that may come
    /// from elsewhere, and readers cannot see where a variable was set. Read the keys that
    /// are needed. `EXTR_SKIP` keeps existing variables and is left alone.
    ExtractCall,
    "extract-call",
    Strict,
    Warning,
    ["security", "cwe-621"],
    "array keys are turned into local variables with `extract`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("extract(") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "extract")
        .filter(|c| c.arg(1).and_then(plain_name).is_none_or(|f| f != "extr_skip"))
        .map(|c| c.node)
        .collect();
    for node in found {
        cx.report(node, "`extract` creates and overwrites local variables from array keys").emit();
    }
}

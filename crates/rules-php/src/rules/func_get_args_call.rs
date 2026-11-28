use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `func_get_args()`: a function that reads its arguments this way hides from its
    /// signature what it takes. A variadic parameter, `function f(...$values)`, says it and
    /// can carry a type.
    FuncGetArgsCall,
    "func-get-args-call",
    Strict,
    Note,
    ["style"],
    "a function reads its arguments with `func_get_args`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("func_get_arg") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "func_get_args" | "func_get_arg" | "func_num_args"))
        .map(|c| (c.node, c.name().to_owned()))
        .collect();
    for (node, name) in found {
        cx.report(node, format!("`{name}` hides the arguments from the signature"))
            .note("declare a variadic parameter")
            .emit();
    }
}

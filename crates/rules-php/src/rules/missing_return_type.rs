use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// A function or method without a return type: callers cannot see what it gives back,
    /// and PHP cannot check it. Constructors, destructors and `__clone`, which cannot
    /// declare one, are left alone.
    MissingReturnType,
    "missing-return-type",
    Strict,
    Note,
    ["maintainability"],
    "a function has no return type",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(FUNCTION_DECL)
        .chain(cx.nodes_of(METHOD_DECL))
        .filter(|f| f.child(RETURN_TYPE).is_none())
        .filter_map(|f| f.child(NAME))
        .filter(|n| {
            !matches!(n.text().to_ascii_lowercase().as_slice(), b"__construct" | b"__destruct" | b"__clone")
        })
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` has no return type")).emit();
    }
}

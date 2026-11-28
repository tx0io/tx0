use tx0_rule::Context;

use crate::classes::classes;

rule! {
    /// A class that implements `Serializable` without also declaring `__serialize` and
    /// `__unserialize`: PHP 8.1 deprecates the interface's `serialize` and `unserialize`
    /// methods as the only way to serialize, and prints a notice for such a class. The
    /// magic methods return and take a plain array and replace the interface.
    SerializableWithoutMagicMethods,
    "serializable-without-magic-methods",
    Recommended,
    Warning,
    ["maintainability"],
    "a class implements `Serializable` without `__serialize` and `__unserialize`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("Serializable") {
        return;
    }
    let classes = classes(cx);
    let tree = cx.tree();
    let found: Vec<_> = classes
        .all
        .iter()
        .filter(|c| c.kind != tx0_php::kind::INTERFACE_DECL)
        .filter(|c| c.implements.iter().any(|i| i.eq_ignore_ascii_case("Serializable")))
        .filter(|c| c.method("__serialize").is_none() || c.method("__unserialize").is_none())
        .filter_map(|c| tree.node(c.node).child(tx0_php::kind::NAME))
        .collect();
    for name in found {
        cx.report(name, "this class implements `Serializable` but lacks `__serialize` or `__unserialize`")
            .note("PHP 8.1 deprecates `Serializable` alone; add the magic methods")
            .emit();
    }
}

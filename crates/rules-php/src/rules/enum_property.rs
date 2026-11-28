use tx0_php::kind::{CLASS_BODY, ENUM_DECL, PROPERTY_DECL};
use tx0_rule::Context;

rule! {
    /// A property declared in an enum: enum cases are singletons without state, so PHP
    /// rejects properties in enums with a compile error. Constants or methods hold what
    /// belongs to every case.
    EnumProperty,
    "enum-property",
    Default,
    Error,
    ["bug"],
    "an enum declares a property",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("enum ") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(ENUM_DECL)
        .filter_map(|e| e.child(CLASS_BODY))
        .flat_map(|b| b.children().filter(|m| m.kind() == PROPERTY_DECL))
        .collect();
    for decl in found {
        cx.report(decl, "enums cannot have properties").emit();
    }
}

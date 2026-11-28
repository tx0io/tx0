use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// `public readonly $id;` or `public readonly int $id = 0;`: a readonly property
    /// needs a type and cannot have a default value, and a static one is not allowed.
    /// PHP stops with a compile error. Set the value in the constructor.
    InvalidReadonlyProperty,
    "invalid-readonly-property",
    Default,
    Error,
    ["bug"],
    "a readonly property has no type, a default value or is static",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("readonly") {
        return;
    }
    let mut found = Vec::new();
    for decl in cx.nodes_of(PROPERTY_DECL) {
        if !has_modifier(decl, READONLY_KW) {
            continue;
        }
        let typed = decl.children().any(|c| {
            matches!(c.kind(), NAMED_TYPE | NULLABLE_TYPE | UNION_TYPE | INTERSECTION_TYPE | PAREN_TYPE)
        });
        for item in decl.children().filter(|c| c.kind() == PROPERTY_ITEM) {
            let problem = if !typed {
                Some("a readonly property needs a type")
            } else if has_modifier(decl, STATIC_KW) {
                Some("a readonly property cannot be static")
            } else if item.children().count() > 1 && item.child(PROPERTY_HOOKS).is_none() {
                Some("a readonly property cannot have a default value")
            } else {
                None
            };
            if let Some(problem) = problem {
                found.push((item, problem));
            }
        }
    }
    for (item, problem) in found {
        cx.report(item, problem).emit();
    }
}

use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{CLASSES, plain_name};

rule! {
    /// `self::LIMIT` or `parent::boot()` in a function outside any class: there is no class
    /// for the name to mean, and PHP throws an `Error` when the line runs. Closures, which
    /// can be bound to a class later, are left alone.
    SelfOutsideClass,
    "self-outside-class",
    Default,
    Error,
    ["bug"],
    "`self`, `static` or `parent` is used outside a class",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("self::") && !cx.text().contains("parent::") && !cx.text().contains("static::") {
        return;
    }
    let mut found = Vec::new();
    for kind in [STATIC_CALL, CLASS_CONST, STATIC_PROPERTY] {
        for node in cx.nodes_of(kind) {
            let Some(name) = node.first_child().and_then(plain_name) else { continue };
            if !matches!(name.as_str(), "self" | "static" | "parent") {
                continue;
            }
            let inside = node
                .ancestors()
                .any(|a| CLASSES.contains(&a.kind()) || matches!(a.kind(), CLOSURE | ARROW_FN));
            if !inside {
                found.push((node, name));
            }
        }
    }
    for (node, name) in found {
        cx.report(node, format!("`{name}` has no class to refer to here")).emit();
    }
}

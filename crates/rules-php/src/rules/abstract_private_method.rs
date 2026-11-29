use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// `abstract private function f();` in a class: a private method cannot be
    /// implemented by a child class, so PHP rejects the declaration. Traits are the
    /// exception since PHP 8.0 and are left alone.
    AbstractPrivateMethod,
    "abstract-private-method",
    Default,
    Error,
    ["bug"],
    "a method of a class is both abstract and private",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("abstract") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(METHOD_DECL)
        .filter(|m| has_modifier(*m, ABSTRACT_KW) && has_modifier(*m, PRIVATE_KW))
        .filter(|m| {
            m.ancestors()
                .find(|a| crate::syntax::CLASSES.contains(&a.kind()))
                .is_some_and(|c| c.kind() != TRAIT_DECL)
        })
        .filter_map(|m| m.child(NAME))
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` is abstract and private, so nothing can implement it")).emit();
    }
}

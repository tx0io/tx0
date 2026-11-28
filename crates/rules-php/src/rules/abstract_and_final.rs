use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// `abstract final class` or `abstract final function`: an abstract declaration must be
    /// extended or overridden and a final one cannot be, so PHP rejects the combination
    /// with a compile error.
    AbstractAndFinal,
    "abstract-and-final",
    Default,
    Error,
    ["bug"],
    "a class or method is declared both `abstract` and `final`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("abstract") || !cx.text().contains("final") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(CLASS_DECL)
        .chain(cx.nodes_of(METHOD_DECL))
        .filter(|d| has_modifier(*d, ABSTRACT_KW) && has_modifier(*d, FINAL_KW))
        .filter_map(|d| d.child(NAME))
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` cannot be both abstract and final")).emit();
    }
}

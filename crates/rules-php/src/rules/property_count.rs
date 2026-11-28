use tx0_php::kind::{
    CLASS_BODY, METHOD_DECL, MODIFIERS, NAME, PARAM, PARAM_LIST, PROPERTY_DECL, PROPERTY_ITEM,
};
use tx0_rule::Context;

use crate::syntax::{CLASSES, declared_name};

rule! {
    /// A class with more properties than the maximum, 15 by default, promoted constructor
    /// parameters included: that much state is hard to keep consistent and usually
    /// belongs to several objects. The maximum is the parameter `max`.
    PropertyCount,
    "property-count",
    Strict,
    ["maintainability"],
    "a class has more properties than the configured maximum",
    params: [("max", 15, "the most properties a class may have")],
}

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let mut found = Vec::new();
    for kind in CLASSES {
        for class in cx.nodes_of(kind) {
            let Some(body) = class.child(CLASS_BODY) else { continue };
            let declared: usize = body
                .children()
                .filter(|m| m.kind() == PROPERTY_DECL)
                .map(|d| d.children().filter(|c| c.kind() == PROPERTY_ITEM).count())
                .sum();
            let promoted = body
                .children()
                .filter(|m| {
                    m.kind() == METHOD_DECL
                        && m.child(NAME).is_some_and(|n| n.text().eq_ignore_ascii_case(b"__construct"))
                })
                .filter_map(|m| m.child(PARAM_LIST))
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM && p.child(MODIFIERS).is_some())
                .count();
            let count = declared + promoted;
            if i64::try_from(count).unwrap_or(i64::MAX) > max {
                found.push((declared_name(class).unwrap_or(class), count));
            }
        }
    }
    for (at, count) in found {
        cx.report(at, format!("this class has {count} properties, more than {max}"))
            .note("group related state into objects of its own")
            .emit();
    }
}

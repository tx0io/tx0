use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `private $items;`: since PHP 7.4 properties can declare a type, which PHP then
    /// checks on every write, so a wrong value fails where it is assigned instead of where
    /// it is used.
    ///
    /// Reported only where `composer.json` requires PHP 7.4 or later.
    MissingPropertyType,
    "missing-property-type",
    All,
    Note,
    ["maintainability"],
    "a property has no type",
    php: (7, 4),
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(PROPERTY_DECL) {
        let typed = decl.children().any(|c| {
            matches!(c.kind(), NAMED_TYPE | NULLABLE_TYPE | UNION_TYPE | INTERSECTION_TYPE | PAREN_TYPE)
        });
        if typed {
            continue;
        }
        for item in decl.children().filter(|c| c.kind() == PROPERTY_ITEM) {
            if let Some(var) = item.child(VARIABLE) {
                found.push((var, variable_name(var).unwrap_or_default().to_owned()));
            }
        }
    }
    for (var, name) in found {
        cx.report(var, format!("the property `${name}` has no type")).emit();
    }
}

use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `private $items;`: since PHP 7.4 properties can declare a type, which PHP then
    /// checks on every write, so a wrong value fails where it is assigned instead of where
    /// it is used. In a class that extends another, the properties that Laravel's base
    /// classes and `Exception` declare without a type (`$fillable`, `$casts`, `$signature`,
    /// `$message` and the like) are left alone: PHP refuses a type on their redeclaration.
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

/// Properties that the parent classes of Laravel and PHP's `Exception` declare without a
/// type. A subclass redeclares them to configure the parent, and PHP refuses a type on
/// such a redeclaration.
const UNTYPED_IN_PARENT: [&str; 50] = [
    // Eloquent models.
    "fillable",
    "guarded",
    "casts",
    "hidden",
    "visible",
    "table",
    "primaryKey",
    "keyType",
    "incrementing",
    "timestamps",
    "with",
    "withCount",
    "appends",
    "connection",
    "dates",
    "dateFormat",
    "perPage",
    "touches",
    "attributes",
    "observables",
    // Commands, middleware, form requests, factories, jobs.
    "signature",
    "description",
    "except",
    "redirect",
    "redirectRoute",
    "redirectAction",
    "errorBag",
    "stopOnFirstFailure",
    "model",
    "tries",
    "timeout",
    "backoff",
    "queue",
    "maxExceptions",
    // Service providers, kernels, the exception handler, trusted proxies.
    "listen",
    "subscribe",
    "policies",
    "middleware",
    "middlewareGroups",
    "middlewareAliases",
    "routeMiddleware",
    "commands",
    "dontReport",
    "dontFlash",
    "proxies",
    "headers",
    // Exception.
    "message",
    "code",
    "file",
    "line",
];

/// Whether a property of a class that extends another has a name its parent declares
/// without a type, as Eloquent's `$fillable`.
fn redeclares(decl: tx0_syntax::SyntaxNode<'_>, name: &str) -> bool {
    UNTYPED_IN_PARENT.contains(&name)
        && decl
            .ancestors()
            .find(|a| a.kind() == CLASS_DECL || a.kind() == ANON_CLASS)
            .is_some_and(|c| c.child(EXTENDS_CLAUSE).is_some())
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
            if let Some(var) = item.child(VARIABLE)
                && !redeclares(decl, variable_name(var).unwrap_or_default())
            {
                found.push((var, variable_name(var).unwrap_or_default().to_owned()));
            }
        }
    }
    for (var, name) in found {
        cx.report(var, format!("the property `${name}` has no type")).emit();
    }
}

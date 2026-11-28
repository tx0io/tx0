use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::plain_name;

rule! {
    /// `new Shape()` where `Shape` is an abstract class, an interface, a trait or an enum
    /// declared in the same file: none of them can be instantiated, and the expression
    /// throws an `Error`. Names are compared in the same namespace only, by their last
    /// part, and only in files with one namespace at most.
    AbstractClassInstantiated,
    "abstract-class-instantiated",
    Default,
    Error,
    ["bug"],
    "an abstract class, interface, trait or enum is instantiated with `new`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("new ") || cx.nodes_of(NAMESPACE_DECL).count() > 1 {
        return;
    }
    let classes = classes(cx);
    let mut found = Vec::new();
    for new in cx.nodes_of(NEW_EXPR) {
        let Some(name) = new.first_child().and_then(plain_name) else { continue };
        if name.contains('\\') {
            continue;
        }
        let Some(class) =
            classes.all.iter().find(|c| c.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&name)))
        else {
            continue;
        };
        let what = match class.kind {
            INTERFACE_DECL => "an interface",
            TRAIT_DECL => "a trait",
            ENUM_DECL => "an enum",
            CLASS_DECL if class.is_abstract => "abstract",
            _ => continue,
        };
        found.push((new, class.name.clone().unwrap_or_default(), what));
    }
    for (new, name, what) in found {
        let message =
            if what == "abstract" { format!("`{name}` is abstract") } else { format!("`{name}` is {what}") };
        cx.report(new, format!("{message} and cannot be instantiated")).emit();
    }
}

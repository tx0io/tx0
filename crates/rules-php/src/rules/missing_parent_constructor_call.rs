use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;

rule! {
    /// A constructor in a class that extends another, without `parent::__construct()`: the
    /// parent's own setup does not run, and its properties stay uninitialized. Parents
    /// without a constructor need no call, but whether one exists is in another file, so
    /// the rule is in the strict set.
    MissingParentConstructorCall,
    "missing-parent-constructor-call",
    Strict,
    Note,
    ["bug"],
    "a constructor of a subclass does not call the parent constructor",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("__construct") || !cx.text().contains("extends") {
        return;
    }
    let classes = classes(cx);
    let tree = cx.tree();
    let mut found = Vec::new();
    for class in classes.all.iter().filter(|c| c.extends && matches!(c.kind, CLASS_DECL | ANON_CLASS)) {
        let Some(constructor) = class.method("__construct") else { continue };
        let node = tree.node(constructor.node);
        let calls_parent = node.descendants().any(|d| {
            d.kind() == STATIC_CALL
                && d.first_child().and_then(crate::syntax::plain_name).is_some_and(|n| n == "parent")
                && crate::syntax::method_name(d).is_some_and(|m| m == "__construct")
        });
        if node.child(BLOCK).is_some() && !calls_parent {
            found.extend(node.child(NAME));
        }
    }
    for name in found {
        cx.report(name, "this constructor does not call `parent::__construct()`").emit();
    }
}

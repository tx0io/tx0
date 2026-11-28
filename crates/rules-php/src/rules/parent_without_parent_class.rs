use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::plain_name;

rule! {
    /// `parent::__construct()` in a class that extends nothing: there is no parent, and
    /// PHP stops with a compile error. Traits are left alone, since `parent` there means
    /// the parent of the class that uses the trait.
    ParentWithoutParentClass,
    "parent-without-parent-class",
    Default,
    Error,
    ["bug"],
    "`parent::` is used in a class without a parent class",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("parent::") {
        return;
    }
    let classes = classes(cx);
    let mut found = Vec::new();
    for kind in [STATIC_CALL, CLASS_CONST, STATIC_PROPERTY] {
        for node in cx.nodes_of(kind) {
            if node.first_child().and_then(plain_name).is_none_or(|n| n != "parent") {
                continue;
            }
            if crate::classes::rebindable(node) {
                continue;
            }
            let Some(class) = classes.around(node) else { continue };
            if matches!(class.kind, CLASS_DECL | ENUM_DECL | ANON_CLASS) && !class.extends {
                found.push(node);
            }
        }
    }
    for node in found {
        cx.report(node, "the class has no parent class").emit();
    }
}

use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;

rule! {
    /// A constructor in a class that extends another, without `parent::__construct()`: the
    /// parent's own setup does not run, and its properties stay uninitialized. Only a
    /// parent declared in the same file with a constructor of its own is known to need the
    /// call; a parent without one would make the call a fatal error, so classes whose
    /// parent is elsewhere are left alone.
    MissingParentConstructorCall,
    "missing-parent-constructor-call",
    Strict,
    Note,
    ["bug"],
    "a constructor of a subclass does not call the parent constructor",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("__construct") || !cx.text_has("extends") {
        return;
    }
    let classes = classes(cx);
    let tree = cx.tree();
    let mut found = Vec::new();
    for class in classes.all.iter().filter(|c| c.extends && matches!(c.kind, CLASS_DECL | ANON_CLASS)) {
        let Some(constructor) = class.method("__construct") else { continue };
        // Only a parent declared in this file shows that it has a constructor to call.
        let parent = tree
            .node(class.node)
            .child(EXTENDS_CLAUSE)
            .and_then(|e| e.child(NAMED_TYPE))
            .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase());
        let short = parent.as_deref().map(|p| p.rsplit('\\').next().unwrap_or(p).to_owned());
        let has_constructor = classes.all.iter().any(|c| {
            c.node != class.node
                && c.name.as_deref().is_some_and(|n| Some(n.to_ascii_lowercase()) == short)
                && c.method("__construct").is_some_and(|m| tree.node(m.node).child(BLOCK).is_some())
        });
        if !has_constructor {
            continue;
        }
        let node = tree.node(constructor.node);
        let calls_parent = node.descendants().any(|d| {
            d.kind() == STATIC_CALL
                && d.first_child().and_then(crate::syntax::plain_name).is_some_and(|n| n == "parent")
                // `parent::Text_Diff(...)`: the constructor of PHP 4 style, by the class name.
                && crate::syntax::method_name(d).is_some_and(|m| m == "__construct" || Some(&m) == short.as_ref())
        });
        if node.child(BLOCK).is_some() && !calls_parent {
            found.extend(node.child(NAME));
        }
    }
    for name in found {
        cx.report(name, "this constructor does not call `parent::__construct()`").emit();
    }
}

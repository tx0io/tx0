use tx0_php::kind::{CLASS_DECL, NAME};
use tx0_rule::Context;

use crate::classes::classes;

rule! {
    /// `class PaymentException {}` without `extends`: only classes that extend
    /// `Exception` or `Error` can be thrown, so `throw new PaymentException()` is itself
    /// an `Error`. A class named like an exception that extends nothing, implements
    /// nothing and is thrown in the same file was meant to extend one.
    ExceptionClassWithoutBase,
    "exception-class-without-base",
    Default,
    Error,
    ["bug"],
    "a class named as an exception extends no other class",
}

/// Whether the file throws an object of the class: `throw new Name(...)`.
fn thrown(cx: &Context<'_>, name: &str) -> bool {
    cx.nodes_of(tx0_php::kind::THROW_EXPR).any(|t| {
        t.first_child()
            .filter(|n| n.kind() == tx0_php::kind::NEW_EXPR)
            .and_then(tx0_syntax::SyntaxNode::first_child)
            .and_then(crate::syntax::plain_name)
            .is_some_and(|n| n.rsplit('\\').next().is_some_and(|last| last.eq_ignore_ascii_case(name)))
    })
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("Exception") {
        return;
    }
    let classes = classes(cx);
    let tree = cx.tree();
    let found: Vec<_> = classes
        .all
        .iter()
        .filter(|c| c.kind == CLASS_DECL && !c.extends && c.implements.is_empty())
        .filter(|c| c.name.as_deref().is_some_and(|n| n.ends_with("Exception") && thrown(cx, n)))
        .filter_map(|c| tree.node(c.node).child(NAME))
        .collect();
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` extends nothing, so it cannot be thrown"))
            .note("extend `Exception` or one of its subclasses")
            .emit();
    }
}

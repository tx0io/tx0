use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// A method of an interface that is private, protected, final or abstract, or that has
    /// a body: interface methods are public declarations without code, and PHP rejects the
    /// others with a compile error.
    InvalidInterfaceMethod,
    "invalid-interface-method",
    Default,
    Error,
    ["bug"],
    "an interface method is declared in a way PHP does not accept",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("interface ") {
        return;
    }
    let mut found = Vec::new();
    for body in cx.nodes_of(INTERFACE_DECL).filter_map(|i| i.child(CLASS_BODY)) {
        for method in body.children().filter(|m| m.kind() == METHOD_DECL) {
            let problem = if has_modifier(method, PRIVATE_KW) || has_modifier(method, PROTECTED_KW) {
                Some("interface methods must be public")
            } else if has_modifier(method, FINAL_KW) {
                Some("interface methods cannot be final")
            } else if has_modifier(method, ABSTRACT_KW) {
                Some("interface methods cannot be declared abstract")
            } else if method.child(BLOCK).is_some() {
                Some("interface methods cannot have a body")
            } else {
                None
            };
            if let Some(problem) = problem {
                found.push((method.child(NAME).unwrap_or(method), problem));
            }
        }
    }
    for (node, problem) in found {
        cx.report(node, problem).emit();
    }
}

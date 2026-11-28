use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// A function or method whose body is empty and has no comment: callers expect it to
    /// do something, and readers cannot tell an intentional no-op from forgotten code. A
    /// comment that says why it is empty, or an exception for unsupported operations,
    /// makes it clear. Constructors, abstract and interface methods are left alone.
    EmptyFunctionBody,
    "empty-function-body",
    Strict,
    Note,
    ["smell"],
    "a function body is empty without a comment",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for function in cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(METHOD_DECL)) {
        let Some(body) = function.child(BLOCK) else { continue };
        if body.children().next().is_some() || crate::syntax::has_comment(body) {
            continue;
        }
        let name = function.child(NAME);
        if name.is_some_and(|n| n.text().eq_ignore_ascii_case(b"__construct"))
            || has_modifier(function, ABSTRACT_KW)
        {
            continue;
        }
        found.extend(name);
    }
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` has an empty body"))
            .note("say why in a comment, or throw for unsupported operations")
            .emit();
    }
}

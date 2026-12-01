use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{method_name, plain_name, variable_name};

rule! {
    /// A method whose whole body is `return parent::same($a, $b);` with its own
    /// parameters in order: it does what the inherited method does, and only adds code to
    /// read. Methods with a doc comment or attributes, which often change what the
    /// method documents or how a framework sees it, are left alone, and so are methods with
    /// a parameter that declares a property (`private readonly Album $album` in a
    /// constructor) or has a default value, which may differ from the parent's.
    OverrideOnlyCallsParent,
    "override-only-calls-parent",
    Recommended,
    Warning,
    ["smell"],
    "a method only calls the parent method of the same name",
}

/// The parent call a body consists of, if it is one statement.
fn only_call(body: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut statements = body.children();
    let statement = statements.next()?;
    if statements.next().is_some() {
        return None;
    }
    let call = match statement.kind() {
        RETURN_STMT | EXPR_STMT => statement.first_child()?,
        _ => return None,
    };
    (call.kind() == STATIC_CALL && call.first_child().and_then(plain_name).is_some_and(|n| n == "parent"))
        .then_some(call)
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("parent::") {
        return;
    }
    let mut found = Vec::new();
    for method in cx.nodes_of(METHOD_DECL) {
        if method.child(ATTRIBUTE_LIST).is_some()
            || method.first_token().is_some_and(|t| t.leading_trivia().any(|p| p.kind() == DOC_COMMENT))
        {
            continue;
        }
        let (Some(name), Some(body), Some(params)) =
            (method.child(NAME), method.child(BLOCK), method.child(PARAM_LIST))
        else {
            continue;
        };
        let Some(call) = only_call(body) else { continue };
        let changes = params
            .children()
            .filter(|p| p.kind() == PARAM)
            .any(|p| p.child(MODIFIERS).is_some() || p.child_token(EQ).is_some());
        if changes {
            continue;
        }
        let lower = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
        if method_name(call).as_deref() != Some(lower.as_str()) {
            continue;
        }
        let declared: Vec<&str> =
            params.children().filter_map(|p| p.child(VARIABLE)).filter_map(variable_name).collect();
        let passed: Vec<Option<&str>> = call
            .child(ARG_LIST)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .map(variable_name)
            .collect();
        if passed.len() == declared.len() && passed.iter().zip(&declared).all(|(p, d)| *p == Some(*d)) {
            found.push(name);
        }
    }
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` only calls the parent method"))
            .note("remove it and let the parent method be inherited")
            .emit();
    }
}

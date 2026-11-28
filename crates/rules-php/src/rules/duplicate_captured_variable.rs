use tx0_php::kind::{CLOSURE_USE, CLOSURE_VAR, PARAM, PARAM_LIST, VARIABLE};
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `function ($a) use ($b, $b)` or `function ($a) use ($a)`: a closure cannot capture a
    /// variable twice, or capture one with the name of its own parameter; PHP stops with a
    /// compile error.
    DuplicateCapturedVariable,
    "duplicate-captured-variable",
    Default,
    Error,
    ["bug"],
    "a closure captures a variable twice or one named like its parameter",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("use (") && !cx.text().contains("use(") {
        return;
    }
    let mut found = Vec::new();
    for clause in cx.nodes_of(CLOSURE_USE) {
        let params: Vec<&str> = clause
            .parent()
            .and_then(|c| c.child(PARAM_LIST))
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|p| p.kind() == PARAM)
            .filter_map(|p| p.child(VARIABLE).and_then(variable_name))
            .collect();
        let mut seen: Vec<&str> = Vec::new();
        for var in clause.children().filter(|c| c.kind() == CLOSURE_VAR).filter_map(|c| c.child(VARIABLE)) {
            let Some(name) = variable_name(var) else { continue };
            if seen.contains(&name) {
                found.push((var, format!("`${name}` is captured twice")));
            } else if params.contains(&name) {
                found.push((var, format!("`${name}` is both a parameter and captured")));
            }
            seen.push(name);
        }
    }
    for (var, message) in found {
        cx.report(var, message).emit();
    }
}

use tx0_php::kind::*;
use tx0_rule::Context;

use super::scopes;
use crate::scope::Access;
use crate::syntax::variable_name;

rule! {
    /// `function () use ($config) { ... }` where the body never mentions `$config`: the
    /// capture copies a value for nothing, and suggests a dependency that is not there.
    UnusedCapturedVariable,
    "unused-captured-variable",
    Recommended,
    Warning,
    ["smell"],
    "a variable captured by a closure's `use` is never used in it",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains(" use (") && !cx.text().contains(" use(") {
        return;
    }
    let scopes = scopes(cx);
    let tree = cx.tree();
    let mut found = Vec::new();
    for function in &scopes.functions {
        let node = tree.node(function.node);
        if node.kind() != CLOSURE || function.dynamic {
            continue;
        }
        for var in node
            .child(CLOSURE_USE)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter_map(|c| c.child(VARIABLE))
        {
            let Some(name) = variable_name(var) else { continue };
            let unused = function
                .variables
                .get(name)
                .is_none_or(|uses| uses.iter().all(|u| u.access == Access::Binding));
            if unused {
                found.push((var, name.to_owned()));
            }
        }
    }
    for (var, name) in found {
        cx.report(var, format!("`${name}` is captured but never used")).emit();
    }
}

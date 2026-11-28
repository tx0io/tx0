use tx0_php::kind::{PARAM, PARAM_LIST, VARIABLE};
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `function f($a, $b, $a)`: two parameters with the same name are a compile error,
    /// and the second was usually meant to have another name.
    DuplicateParameter,
    "duplicate-parameter",
    Default,
    Error,
    ["bug"],
    "a function has two parameters with the same name",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for list in cx.nodes_of(PARAM_LIST) {
        let mut names: Vec<&str> = Vec::new();
        for param in list.children().filter(|p| p.kind() == PARAM) {
            let Some(var) = param.child(VARIABLE) else { continue };
            let Some(name) = variable_name(var) else { continue };
            if names.contains(&name) {
                found.push((var, name.to_owned()));
            } else {
                names.push(name);
            }
        }
    }
    for (var, name) in found {
        cx.report(var, format!("the parameter `${name}` is declared twice")).emit();
    }
}

use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{FUNCTIONS, variable_name};

rule! {
    /// `function save($name) { $name = trim($name); ... }`: assigning a new value to a
    /// parameter hides what the caller passed, so code further down and readers can no
    /// longer tell the argument from the derived value. A new variable keeps both.
    ParameterReassigned,
    "parameter-reassigned",
    Strict,
    Note,
    ["maintainability"],
    "a parameter is assigned a new value",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for function in cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(METHOD_DECL)).chain(cx.nodes_of(CLOSURE)) {
        let (Some(list), Some(body)) = (function.child(PARAM_LIST), function.child(BLOCK)) else { continue };
        let params: Vec<&str> = list
            .children()
            .filter(|p| p.kind() == PARAM && p.child_token(AMP).is_none())
            .filter_map(|p| p.child(VARIABLE).and_then(variable_name))
            .collect();
        if params.is_empty() {
            continue;
        }
        let mut reported: Vec<&str> = Vec::new();
        for assign in body.descendants().filter(|d| d.kind() == ASSIGN_EXPR) {
            if assign.ancestors().find(|a| FUNCTIONS.contains(&a.kind())) != Some(function) {
                continue;
            }
            let Some(target) = assign.first_child() else { continue };
            let Some(name) = variable_name(target) else { continue };
            if params.contains(&name) && !reported.contains(&name) {
                reported.push(name);
                found.push((target, name.to_owned()));
            }
        }
    }
    for (target, name) in found {
        cx.report(target, format!("the parameter `${name}` is assigned a new value"))
            .note("assign to a new variable")
            .emit();
    }
}

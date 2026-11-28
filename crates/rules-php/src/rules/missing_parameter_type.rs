use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::variable_name;

rule! {
    /// `function total($items)`: a parameter without a type accepts anything, so a wrong
    /// argument fails later and further away, if at all. Parameters of closures and arrow
    /// functions, whose types are usually clear from where they are passed, are left
    /// alone.
    MissingParameterType,
    "missing-parameter-type",
    Strict,
    Note,
    ["maintainability"],
    "a parameter has no type",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for function in cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(METHOD_DECL)) {
        let Some(list) = function.child(PARAM_LIST) else { continue };
        for param in list.children().filter(|p| p.kind() == PARAM) {
            let typed = param.children().any(|c| {
                matches!(c.kind(), NAMED_TYPE | NULLABLE_TYPE | UNION_TYPE | INTERSECTION_TYPE | PAREN_TYPE)
            });
            if !typed && let Some(var) = param.child(VARIABLE) {
                found.push((var, variable_name(var).unwrap_or_default().to_owned()));
            }
        }
    }
    for (var, name) in found {
        cx.report(var, format!("the parameter `${name}` has no type")).emit();
    }
}

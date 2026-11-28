use tx0_php::kind::*;
use tx0_rule::Context;

use super::scopes;
use crate::scope::Access;
use crate::syntax::{has_modifier, variable_name};

rule! {
    /// A parameter of a function, a private method or a closure that the body never uses:
    /// callers pass a value that changes nothing, which misleads them about what the
    /// function depends on. Methods that are not private may have to match a parent or
    /// an interface and are left alone, as are bodies that read their arguments
    /// dynamically, promoted constructor parameters and parameters named `$_` or
    /// starting with `$unused`. Closures are often passed where a fixed signature is
    /// expected, so only parameters after the last one used are reported for them.
    UnusedParameter,
    "unused-parameter",
    Recommended,
    Warning,
    ["smell"],
    "a parameter is never used in the function body",
}

/// The variable and name of a parameter that the function never uses.
fn unused<'a>(
    function: &crate::scope::Function,
    p: tx0_syntax::SyntaxNode<'a>,
) -> Option<(tx0_syntax::SyntaxNode<'a>, String)> {
    let var = p.child(VARIABLE)?;
    let name = variable_name(var)?;
    if name.starts_with("unused") || name.starts_with('_') {
        return None;
    }
    let uses = function.variables.get(name)?;
    uses.iter().all(|u| u.access == Access::Binding).then(|| (var, name.to_owned()))
}

fn check(cx: &mut Context<'_>) {
    let scopes = scopes(cx);
    let tree = cx.tree();
    let mut found = Vec::new();
    for function in &scopes.functions {
        let node = tree.node(function.node);
        if function.dynamic || node.child(BLOCK).is_none() {
            continue;
        }
        let private = node.kind() == METHOD_DECL && has_modifier(node, PRIVATE_KW);
        if node.kind() == METHOD_DECL && !private {
            continue;
        }
        let Some(list) = node.child(PARAM_LIST) else { continue };
        let params: Vec<_> =
            list.children().filter(|p| p.kind() == PARAM && p.child(MODIFIERS).is_none()).collect();
        if node.kind() == CLOSURE {
            for p in params.iter().rev() {
                match unused(function, *p) {
                    Some(hit) => found.push(hit),
                    None => break,
                }
            }
        } else {
            found.extend(params.iter().filter_map(|p| unused(function, *p)));
        }
    }
    for (var, name) in found {
        cx.report(var, format!("the parameter `${name}` is never used")).emit();
    }
}

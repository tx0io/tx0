use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARROW_FUNCTION, CALL_EXPR, DOT3, FUNCTION_DECL, FUNCTION_EXPR, NAME, NAME_REF, PARAM, PARAM_LIST,
    SPREAD_ELEMENT, THIS_KW,
};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{arguments, callee, in_nested_function, recovered, unparen};

/// `function area(width, height) {...} area(w, h, depth)`: arguments beyond the parameters
/// of a function are never seen by it. Either the call passes something the function was
/// meant to use, or the function lost a parameter the callers still pass.
///
/// The called function must be declared in this file, as a function declaration or a
/// `const` initialized with a function or arrow function, not reassigned, without a rest
/// parameter, and not reading `arguments`. Calls with a spread argument are left alone, and
/// so are files with syntax errors and files marked `@flow`.
pub(crate) struct ExtraCallArguments(RuleInfo);

impl ExtraCallArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "extra-call-arguments",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function of this file is called with more arguments than it has parameters",
        ))
    }
}

impl Default for ExtraCallArguments {
    fn default() -> Self {
        Self::new()
    }
}

/// The number of parameters of a function, or `None` if it takes any number.
fn capacity(function: SyntaxNode<'_>) -> Option<usize> {
    if function.kind() == ARROW_FUNCTION && function.child(NAME).is_some() {
        return Some(1);
    }
    let list = function.child(PARAM_LIST)?;
    let params: Vec<SyntaxNode<'_>> = list.children().filter(|p| p.kind() == PARAM).collect();
    if params.iter().any(|p| p.child_token(DOT3).is_some()) {
        return None;
    }
    let uses_arguments = function.text().windows(9).any(|w| w == b"arguments")
        && function
            .descendants()
            .any(|n| n.kind() == NAME_REF && n.text() == b"arguments" && !in_nested_function(n, function));
    if uses_arguments {
        return None;
    }
    let this = params
        .iter()
        .filter(|p| p.child(NAME).and_then(SyntaxNode::first_token).is_some_and(|t| t.kind() == THIS_KW))
        .count();
    Some(params.len() - this)
}

impl Rule for ExtraCallArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() || crate::syntax::flow_file(cx.text()) {
            return;
        }
        let mut scopes = None;
        // The parameters each function takes, by the id of its first node, worked out once:
        // a function of a large file can be called thousands of times.
        let mut capacities: std::collections::BTreeMap<u32, Option<usize>> =
            std::collections::BTreeMap::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call).filter(|c| c.kind() == NAME_REF) else { continue };
            let args = arguments(call);
            if args.is_empty() || args.iter().any(|a| a.kind() == SPREAD_ELEMENT) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(target) else { continue };
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
            let function = match binding.kind {
                BindingKind::Function if binding.node.kind() == FUNCTION_DECL => binding.node,
                BindingKind::Const => match binding.node.children().last().map(unparen) {
                    Some(f) if f.kind() == ARROW_FUNCTION || f.kind() == FUNCTION_EXPR => f,
                    _ => continue,
                },
                _ => continue,
            };
            // Overloads in TypeScript are declared without a body; the implementation decides.
            if function.kind() == FUNCTION_DECL && function.child(tx0_ts::kind::BLOCK).is_none() {
                continue;
            }
            let Some(limit) = *capacities.entry(function.id().0).or_insert_with(|| capacity(function)) else {
                continue;
            };
            if args.len() <= limit || scopes.references(var).any(|r| r.access.writes()) || recovered(call) {
                continue;
            }
            let name = String::from_utf8_lossy(target.text());
            cx.report(
                call,
                format!("`{name}` takes {limit} parameters but is given {} arguments", args.len()),
            )
            .emit();
        }
    }
}

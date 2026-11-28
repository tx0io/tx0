use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARROW_FUNCTION, BLOCK, CALL_EXPR, FUNCTION_EXPR, NAME, NAME_REF, NEW_EXPR, PARAM, PARAM_LIST,
    PREFIX_EXPR, RETURN_STMT, VOID_KW,
};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, callee, in_nested_function, recovered, unparen};

/// `new Promise((resolve) => { if (cached) return cached; ... })`: the value returned from
/// the function given to `new Promise` is ignored. The promise is settled only by calling
/// `resolve` or `reject`, so a promise whose executor returns its result instead never
/// settles.
///
/// Only executors with a block body that never mention their first parameter, the
/// function that resolves the promise, are checked: then a returned value is the only
/// result there is, and it is lost. `return reject(e)` is left alone, and so are `return;`
/// and `return void ...`. `Promise` must be the global one.
pub(crate) struct PromiseExecutorReturn(RuleInfo);

impl PromiseExecutorReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "promise-executor-return",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the executor of a promise returns a value, which does not settle the promise",
        ))
    }
}

impl Default for PromiseExecutorReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PromiseExecutorReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(executor) = arguments(new).first().map(|a| unparen(*a)) else { continue };
            if executor.kind() != ARROW_FUNCTION && executor.kind() != FUNCTION_EXPR {
                continue;
            }
            let Some(body) = executor.child(BLOCK) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee(new).and_then(|c| scopes.global(c)) != Some("Promise") {
                continue;
            }
            let settlers = parameter_names(executor);
            let resolves = settlers.first().is_some_and(|resolve| {
                body.descendants().any(|n| n.kind() == NAME_REF && n.text() == *resolve)
            });
            if resolves {
                continue;
            }
            for ret in body.descendants().filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = ret.first_child().map(unparen) else { continue };
                if in_nested_function(ret, body)
                    || settles(value, &settlers)
                    || is_void(value)
                    || recovered(ret)
                {
                    continue;
                }
                cx.report(ret, "returning from a promise executor does not resolve the promise")
                    .note("call `resolve` with the value instead")
                    .emit();
            }
        }
    }
}

fn parameter_names(function: SyntaxNode<'_>) -> Vec<&[u8]> {
    if let Some(name) = function.child(NAME) {
        return vec![name.text()];
    }
    let Some(list) = function.child(PARAM_LIST) else { return Vec::new() };
    list.children()
        .filter(|p| p.kind() == PARAM)
        .filter_map(|p| p.child(NAME))
        .map(tx0_syntax::SyntaxNode::text)
        .collect()
}

/// Whether an expression calls one of the executor's parameters.
fn settles(value: SyntaxNode<'_>, settlers: &[&[u8]]) -> bool {
    value.kind() == CALL_EXPR
        && callee(value).is_some_and(|c| c.kind() == NAME_REF && settlers.contains(&c.text()))
}

fn is_void(value: SyntaxNode<'_>) -> bool {
    value.kind() == PREFIX_EXPR && value.first_token().is_some_and(|t| t.kind() == VOID_KW)
}

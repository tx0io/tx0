use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxKind, SyntaxNode};
use tx0_ts::kind::{
    ARG_LIST, ARROW_FUNCTION, ASYNC_KW, BLOCK, CALL_EXPR, EXPR_STMT, FUNCTION_EXPR, MEMBER_EXPR, NAME, PARAM,
    PARAM_LIST, PAREN_EXPR, RETURN_STMT, STAR,
};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{in_nested_function, statements, unparen};

/// `const names = users.map(user => { user.name; })`: the callback of `map`, `filter`,
/// `find`, `reduce`, `sort` or another array method that uses its result never returns a
/// value, so the method works with `undefined` and its result is not what was meant.
///
/// Only callbacks with a block body and parameters, whose result the code goes on to use,
/// are reported: when the result is discarded, the call is a loop written with the wrong
/// method, and a callback without parameters or with an empty body returns `undefined` on
/// purpose. Async and generator callbacks return a promise or an iterator in any case.
/// Callbacks that return a value on some paths only are not reported, since an implicit
/// `undefined` there is often meant, as for a `map` whose result is filtered afterwards.
/// The rule is recommended rather than on by default because a method of the same name on
/// another type may expect nothing back.
pub(crate) struct ArrayCallbackReturn(RuleInfo);

impl ArrayCallbackReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-callback-return",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the callback of an array method that uses its result never returns one",
        ))
    }
}

impl Default for ArrayCallbackReturn {
    fn default() -> Self {
        Self::new()
    }
}

/// Array methods that use the result of their callback.
const METHODS: [&str; 13] = [
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "sort",
    "toSorted",
];

impl Rule for ArrayCallbackReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child().filter(|c| c.kind() == MEMBER_EXPR) else { continue };
            let Some(method) = callee.last_token() else { continue };
            let method = std::str::from_utf8(method.text()).unwrap_or("");
            if !METHODS.contains(&method) && method != "from" {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> =
                call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            let callback = if METHODS.contains(&method) {
                args.first().copied()
            } else if method == "from" {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if callee.first_child().and_then(|o| scopes.global(o)) != Some("Array") {
                    continue;
                }
                args.get(1).copied()
            } else {
                continue;
            };
            let Some(callback) = callback.map(unparen) else { continue };
            if !returns_nothing(callback) || discarded(call) {
                continue;
            }
            // The finding is placed on the parameters rather than on the whole callback.
            let anchor = callback.child(PARAM_LIST).or_else(|| callback.child(NAME)).unwrap_or(callback);
            cx.report(anchor, format!("this callback of `{method}` never returns a value")).emit();
        }
    }
}

/// Whether an expression is a function with parameters and a block body that is not empty
/// and has no `return` with a value, and that is neither async nor a generator.
fn returns_nothing(function: SyntaxNode<'_>) -> bool {
    if function.kind() != ARROW_FUNCTION && function.kind() != FUNCTION_EXPR {
        return false;
    }
    if function.child_token(ASYNC_KW).is_some() || function.child_token(STAR).is_some() {
        return false;
    }
    let parameters = function.child(NAME).is_some()
        || function.child(PARAM_LIST).is_some_and(|p| p.children().any(|c| c.kind() == PARAM));
    let Some(body) = function.child(BLOCK) else { return false };
    if !parameters
        || statements(body).next().is_none()
        || body.descendants().any(|d| d.kind() == SyntaxKind::ERROR)
    {
        return false;
    }
    !body
        .descendants()
        .any(|n| n.kind() == RETURN_STMT && !in_nested_function(n, body) && n.first_child().is_some())
}

/// Whether the result of a call is thrown away, because the call is a statement of its own.
fn discarded(call: SyntaxNode<'_>) -> bool {
    let mut node = call;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
    }
    node.parent().is_some_and(|p| p.kind() == EXPR_STMT)
}

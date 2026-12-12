use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::arguments;

/// A missing argument is `undefined` already, so passing `undefined` explicitly at the end
/// of the list adds noise and suggests the value matters.
///
/// Reported are calls and `new` expressions whose last argument is the global `undefined`,
/// after at least one other argument. Where the count of arguments matters, the
/// `undefined` is meant, and those calls are left alone: a sole argument, which a required
/// parameter of type `T | undefined` needs (`createContext(undefined)`, a state setter, a
/// store's `set`), assertions that compare with `undefined` (`assert.equal(x, undefined)`
/// throws without it), and methods that store or pass on what they are given, such as
/// `map.set(key, undefined)`, `push`, `emit` or `call`.
pub(crate) struct TrailingUndefinedArgument(RuleInfo);

impl TrailingUndefinedArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "trailing-undefined-argument",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a call passes `undefined` as its last argument, which leaving the argument out does",
        ))
    }
}

impl Default for TrailingUndefinedArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrailingUndefinedArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("undefined)") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            let args = arguments(call);
            if args.len() < 2 || counted(call) {
                continue;
            }
            if let Some(last) = args.last().filter(|a| scopes.global(**a) == Some("undefined")) {
                cx.report(*last, "passing `undefined` last is the same as leaving the argument out").emit();
            }
        }
    }
}

/// Methods and functions for which an explicit `undefined` differs from a missing argument:
/// assertions, and calls that store or pass on their arguments.
const COUNTED: [&str; 30] = [
    "equal",
    "notEqual",
    "strictEqual",
    "notStrictEqual",
    "deepEqual",
    "notDeepEqual",
    "deepStrictEqual",
    "notDeepStrictEqual",
    "equals",
    "is",
    "not",
    "same",
    "eq",
    "toBe",
    "toEqual",
    "toStrictEqual",
    "toHaveBeenCalledWith",
    "toHaveBeenLastCalledWith",
    "toHaveBeenNthCalledWith",
    "calledWith",
    "set",
    "setItem",
    "push",
    "unshift",
    "emit",
    "call",
    "apply",
    "postMessage",
    "dispatch",
    "next",
];

/// Whether the callee of a call is one of [`COUNTED`], by its last name.
fn counted(call: tx0_syntax::SyntaxNode<'_>) -> bool {
    crate::syntax::callee(call)
        .and_then(tx0_syntax::SyntaxNode::last_token)
        .is_some_and(|t| COUNTED.contains(&crate::syntax::token_str(t)))
}

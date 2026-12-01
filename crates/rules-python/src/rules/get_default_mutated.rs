use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, AUG_ASSIGN_STMT, CALL_EXPR, DICT_EXPR, EXPR_STMT, LIST_EXPR, SET_EXPR, SUBSCRIPT_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, builtin_callee, method_call};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `groups.get(key, []).append(item)` adds the item to the list stored under `key` only
/// if there is one. When the key is missing, `get` returns the new empty list, the item
/// goes into it, and the list is thrown away with the item, so nothing is recorded.
/// `groups.setdefault(key, []).append(item)` stores the new list first, and a
/// `collections.defaultdict(list)` does the same for every key.
///
/// Reported is a statement that changes the value returned by `.get(key, default)`,
/// where the default is a list, dict or set display or a call of `list`, `dict` or `set`:
/// a call of `append`, `extend`, `insert`, `add` or `update` on it, or an assignment to
/// one of its items.
pub(crate) struct GetDefaultMutated(RuleInfo);

impl GetDefaultMutated {
    pub(crate) fn new() -> Self {
        Self(info(
            "get-default-mutated",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the default that `.get` returns for a missing key is changed and then thrown away",
        ))
    }
}

impl Default for GetDefaultMutated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GetDefaultMutated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&[".get("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            let Some((receiver, method)) = method_call(call) else { continue };
            if ![&b"append"[..], b"extend", b"insert", b"add", b"update"].contains(&method) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if fresh_default(scopes, unparen(receiver)) {
                let method = String::from_utf8_lossy(method).into_owned();
                cx.report(
                    call,
                    format!(
                        "when the key is missing, `{method}` changes a new default that is then thrown away"
                    ),
                )
                .note("use `setdefault(key, default)` to store the default first, or a `defaultdict`")
                .emit();
            }
        }
        for kind in [ASSIGN_STMT, AUG_ASSIGN_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(target) = stmt.first_child().map(unparen).filter(|t| t.kind() == SUBSCRIPT_EXPR)
                else {
                    continue;
                };
                let Some(container) = target.first_child().map(unparen) else { continue };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if fresh_default(scopes, container) {
                    cx.report(
                        target,
                        "when the key is missing, this item is set in a new default that is then thrown away",
                    )
                    .note("use `setdefault(key, default)` to store the default first, or a `defaultdict`")
                    .emit();
                }
            }
        }
    }
}

/// Whether an expression is `.get(key, default)` with a default made fresh by the call.
fn fresh_default(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let Some((_, b"get")) = method_call(expr) else { return false };
    let Some(args) = Args::of(expr) else { return false };
    if args.unpacked || args.positional.len() != 2 || !args.keywords.is_empty() {
        return false;
    }
    let default = unparen(args.positional[1]);
    [LIST_EXPR, DICT_EXPR, SET_EXPR].contains(&default.kind())
        || (Args::of(default).is_some_and(|a| a.positional.is_empty() && a.keywords.is_empty())
            && builtin_callee(scopes, default).is_some_and(|b| ["list", "dict", "set"].contains(&b)))
}

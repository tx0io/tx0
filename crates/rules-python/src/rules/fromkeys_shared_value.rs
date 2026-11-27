use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ATTRIBUTE_EXPR, CALL_EXPR, DICT_COMP, DICT_EXPR, LIST_COMP, LIST_EXPR, SET_COMP, SET_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, callee_last, calls_named};
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `dict.fromkeys(names, [])`: the one list is the value of every key, so appending to
/// one key's list changes them all. `contextvars.ContextVar("v", default=[])` alike shares
/// one default between every context. A comprehension, `{name: [] for name in names}`,
/// makes a value per key.
///
/// Reported are list, dict and set displays and comprehensions, and calls of `list`,
/// `dict`, `set` and `bytearray`, as the value of `dict.fromkeys` or the default of a
/// `ContextVar`.
pub(crate) struct FromkeysSharedValue(RuleInfo);

impl FromkeysSharedValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "fromkeys-shared-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "every key of `dict.fromkeys` or every context of a `ContextVar` gets the same mutable object",
        ))
    }
}

impl Default for FromkeysSharedValue {
    fn default() -> Self {
        Self::new()
    }
}

fn is_mutable(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    let kind = node.kind();
    [LIST_EXPR, DICT_EXPR, SET_EXPR, LIST_COMP, DICT_COMP, SET_COMP].contains(&kind)
        || (kind == CALL_EXPR
            && node
                .first_child()
                .and_then(|c| scopes.builtin(c))
                .is_some_and(|b| matches!(b, "list" | "dict" | "set" | "bytearray")))
}

impl Rule for FromkeysSharedValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_last(call) != Some(b"fromkeys") {
                continue;
            }
            let receiver = call
                .first_child()
                .filter(|c| c.kind() == ATTRIBUTE_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child);
            let Some(receiver) = receiver else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let is_dict = scopes.builtin(receiver) == Some("dict") || unparen(receiver).kind() == DICT_EXPR;
            let value = Args::of(call).and_then(|a| a.get(1, "value"));
            if let Some(value) = value.filter(|v| is_dict && is_mutable(scopes, *v)) {
                found.push((value, "every key of `dict.fromkeys`"));
            }
        }
        for (call, _) in calls_named(cx, &mut scopes, &["contextvars.ContextVar"]) {
            let Some(scopes) = scopes.as_ref() else { continue };
            if let Some(default) =
                Args::of(call).and_then(|a| a.keyword("default")).filter(|d| is_mutable(scopes, *d))
            {
                found.push((default, "every context of this `ContextVar`"));
            }
        }
        for (value, who) in found {
            let shown = one_line(cx, value);
            cx.report(
                value,
                format!("{who} gets this same `{shown}`, so a change through one is seen by all"),
            )
            .emit();
        }
    }
}

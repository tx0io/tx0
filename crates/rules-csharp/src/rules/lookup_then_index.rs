use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, BRACKETED_ARG_LIST, ELEMENT_ACCESS, IF_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, may_vary, plain_path, same_tokens, unparen};

/// `if (map.ContainsKey(key)) { use(map[key]); }` looks the key up twice. `TryGetValue` finds
/// it once and returns the value.
pub(crate) struct LookupThenIndex(RuleInfo);

impl LookupThenIndex {
    pub(crate) fn new() -> Self {
        Self(info(
            "lookup-then-index",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a dictionary is searched with `ContainsKey` and then again with its indexer",
        ))
    }
}

impl Default for LookupThenIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LookupThenIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(cond) = stmt.first_child().map(unparen) else { continue };
            let Some(call) = Call::of(cond).filter(|c| c.named("ContainsKey") && c.arg_count() == 1) else {
                continue;
            };
            let (Some(map), Some(key)) = (call.receiver, call.arguments().next()) else { continue };
            if !plain_path(map) || may_vary(key) {
                continue;
            }
            let Some(then) = stmt.children().nth(1) else { continue };
            let access = then.descendants().find(|n| {
                n.kind() == ELEMENT_ACCESS
                    && n.first_child().is_some_and(|t| same_tokens(t, map))
                    && n.child(BRACKETED_ARG_LIST)
                        .and_then(|a| a.children().next())
                        .and_then(tx0_syntax::SyntaxNode::first_child)
                        .is_some_and(|k| same_tokens(k, key))
                    && n.parent().is_none_or(|p| {
                        !(p.kind() == ASSIGN_EXPR && p.first_child().is_some_and(|l| l.id() == n.id()))
                    })
            });
            if let Some(access) = access {
                cx.report(access, "the key is looked up a second time here")
                    .label(cond, "first looked up here")
                    .note("use `TryGetValue`")
                    .emit();
            }
        }
    }
}

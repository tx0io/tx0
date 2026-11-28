use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IF_STMT, INDEX_EXPR, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{If, arguments, is_builtin_call, same_tokens, statement_call, statements, unparen};

/// `if _, ok := m[k]; ok { delete(m, k) }`: `delete` does nothing when the key is missing,
/// so the lookup before it only repeats the work. `delete(m, k)` alone does the same.
///
/// Reported is an `if` without `else` whose init statement is `_, ok := m[k]`, whose
/// condition is `ok`, and whose only statement is `delete(m, k)` of the same map and key.
pub(crate) struct GuardedDelete(RuleInfo);

impl GuardedDelete {
    pub(crate) fn new() -> Self {
        Self(info(
            "guarded-delete",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a key is looked up before it is deleted, which `delete` does not need",
        ))
    }
}

impl Default for GuardedDelete {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GuardedDelete {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("delete(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            let Some(init) = parts.init.filter(|i| i.kind() == SHORT_VAR_DECL) else { continue };
            if parts.otherwise.is_some() {
                continue;
            }
            let lists: Vec<_> = init.children().collect();
            let [targets, values] = lists[..] else { continue };
            let names: Vec<_> = targets.children().map(tx0_syntax::SyntaxNode::text).collect();
            let [b"_", ok] = names[..] else { continue };
            let Some(lookup) = values.first_child().map(unparen).filter(|v| v.kind() == INDEX_EXPR) else {
                continue;
            };
            if unparen(parts.condition).text() != ok {
                continue;
            }
            let [only] = statements(parts.then)[..] else { continue };
            let Some(call) = statement_call(only) else { continue };
            if !is_builtin_call(&scopes, call, "delete") {
                continue;
            }
            let [map, key] = arguments(call)[..] else { continue };
            let mut index = lookup.children();
            let (Some(m), Some(k)) = (index.next(), index.next()) else { continue };
            if same_tokens(map, m) && same_tokens(key, k) {
                cx.report(init, "`delete` does nothing for a missing key; the lookup is not needed")
                    .note("call `delete` directly")
                    .emit();
            }
        }
    }
}

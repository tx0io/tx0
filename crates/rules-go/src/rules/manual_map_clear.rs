use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, EXPR_LIST, FOR_STMT, NAME, RANGE_CLAUSE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, is_builtin_call, statement_call, statements, unparen};

/// `for k := range m { delete(m, k) }` empties the map key by key, which the builtin
/// `clear(m)` of Go 1.21 does in one call.
///
/// Reported is a `range` loop over a variable with only a key, whose body is the single
/// statement `delete(m, k)` of the same map and key, in a module whose `go.mod` names Go
/// 1.21 or later.
pub(crate) struct ManualMapClear(RuleInfo);

impl ManualMapClear {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-map-clear",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a map is emptied key by key, which `clear` does in one call",
        ))
    }
}

impl Default for ManualMapClear {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualMapClear {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("delete(") || !crate::version::at_least(cx, 21) {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(clause) = stmt.child(RANGE_CLAUSE) else { continue };
            let Some(map) = clause.children().last().map(unparen).filter(|o| o.kind() == NAME) else {
                continue;
            };
            let vars: Vec<&[u8]> = clause
                .children()
                .find(|c| c.kind() == EXPR_LIST)
                .map(|l| l.children().map(tx0_syntax::SyntaxNode::text).collect())
                .unwrap_or_default();
            let [key] = vars[..] else { continue };
            let Some(body) = stmt.child(BLOCK) else { continue };
            let [only] = statements(body)[..] else { continue };
            let Some(call) = statement_call(only) else { continue };
            if !is_builtin_call(&scopes, call, "delete") {
                continue;
            }
            let [m, k] = arguments(call)[..] else { continue };
            if unparen(m).text() == map.text() && unparen(k).text() == key {
                cx.report(clause, format!("`clear({})` empties the map in one call", cx.text_of(map))).emit();
            }
        }
    }
}

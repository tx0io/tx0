use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `if (!map.containsKey(k)) map[k] = v` on a `ConcurrentHashMap` is two operations; another
/// thread can put the key between them. `putIfAbsent`, `computeIfAbsent` and `getOrPut` on
/// a concurrent map do it in one step.
pub(crate) struct ConcurrentMapCheckThenAct(RuleInfo);

impl ConcurrentMapCheckThenAct {
    pub(crate) fn new() -> Self {
        Self(info(
            "concurrent-map-check-then-put",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a concurrent map is checked with `containsKey` and then written, which races with other writers",
        ))
    }
}

impl Default for ConcurrentMapCheckThenAct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConcurrentMapCheckThenAct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(IF_EXPR) {
            let Some(condition) = if_condition(node).map(unparen) else { continue };
            let test = if condition.kind() == PREFIX_EXPR {
                condition.first_child().map(unparen)
            } else {
                Some(condition)
            };
            let Some(test) = test.and_then(Call::of) else { continue };
            if test.name() != Some("containsKey") {
                continue;
            }
            let Some(map) = test.receiver() else { continue };
            if map.kind() != NAME_REF || !concurrent(&scopes, map) {
                continue;
            }
            let (then, _) = if_branches(node);
            let Some(then) = then else { continue };
            let writes = std::iter::once(then).chain(then.descendants()).any(|n| {
                Call::of(n).is_some_and(|c| {
                    matches!(c.name(), Some("put" | "set"))
                        && c.receiver().is_some_and(|r| same_tokens(r, map))
                }) || n.kind() == ASSIGNMENT
                    && n.first_child().is_some_and(|t| {
                        t.kind() == INDEX_EXPR && t.first_child().is_some_and(|m| same_tokens(m, map))
                    })
            });
            if !writes {
                continue;
            }
            cx.report(
                test.node,
                format!(
                    "another thread can put the key between `containsKey` and the write to `{}`",
                    text(map)
                ),
            )
            .note("use `putIfAbsent`, `computeIfAbsent` or `getOrPut`")
            .emit();
        }
    }
}

/// Whether a name refers to a variable declared or created as a concurrent map.
fn concurrent(scopes: &Scopes<'_>, name: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Some(var) = scopes.var_of(name) else { return false };
    let decl = scopes.node(var.decl);
    let declared = declared_type(decl).and_then(type_name);
    let created = initializer(decl).map(unparen).and_then(Call::of).and_then(Call::name);
    [declared, created]
        .into_iter()
        .flatten()
        .any(|n| matches!(n, "ConcurrentHashMap" | "ConcurrentMap" | "ConcurrentSkipListMap"))
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, AUG_ASSIGN_STMT, BLOCK, DEL_STMT, FOR_STMT, NAME, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use crate::syntax::unparen;

use super::info;

/// `for k in d: use(d[k])` hashes every key a second time to find its value. `for k, v in
/// d.items()` hands out key and value together. Loops that assign to `d[k]` are left alone.
pub(crate) struct KeyLoopLookup(RuleInfo);

impl KeyLoopLookup {
    pub(crate) fn new() -> Self {
        Self(info(
            "key-loop-lookup",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a loop over a dict's keys looks each value up again with `d[key]`, where `.items()` gives both",
        ))
    }
}

impl Default for KeyLoopLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeyLoopLookup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let mut parts = stmt.children();
            let (Some(target), Some(iterable)) = (parts.next(), parts.next()) else { continue };
            let iterable = unparen(iterable);
            if target.kind() != NAME || iterable.kind() != NAME {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            let lookups: Vec<_> = block
                .descendants()
                .filter(|n| n.kind() == SUBSCRIPT_EXPR)
                .filter(|n| {
                    let mut c = n.children();
                    c.next().is_some_and(|b| b.kind() == NAME && b.text() == iterable.text())
                        && c.next().is_some_and(|k| k.kind() == NAME && k.text() == target.text())
                })
                .collect();
            let written = lookups.iter().any(|n| {
                n.parent().is_some_and(|p| {
                    (p.kind() == ASSIGN_STMT && p.children().last() != Some(*n))
                        || p.kind() == AUG_ASSIGN_STMT
                        || p.kind() == DEL_STMT
                })
            });
            if let Some(first) = lookups.first().filter(|_| !written) {
                cx.report(*first, "each value is looked up again; `.items()` gives key and value together")
                    .emit();
            }
        }
    }
}

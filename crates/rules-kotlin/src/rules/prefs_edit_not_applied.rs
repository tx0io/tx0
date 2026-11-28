use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `prefs.edit().putBoolean("seen", true)` writes into an editor and drops it: the change is
/// lost unless `apply()` or `commit()` is called. The `edit { ... }` extension applies by
/// itself.
pub(crate) struct PrefsEditNotApplied(RuleInfo);

impl PrefsEditNotApplied {
    pub(crate) fn new() -> Self {
        Self(info(
            "preferences-edit-not-applied",
            Tier::Default,
            Level::Warning,
            &["bug", "android"],
            "changes to `SharedPreferences` are made in an editor that is never applied",
        ))
    }
}

impl Default for PrefsEditNotApplied {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrefsEditNotApplied {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("edit")
                || call.arg_count() != 0
                || !call.lambdas().is_empty()
                || call.receiver().is_none()
            {
                continue;
            }
            let chain = chain_after(node);
            let edits = chain
                .iter()
                .any(|c| c.name().is_some_and(|n| n.starts_with("put") || n == "remove" || n == "clear"));
            let applied = chain.iter().any(|c| matches!(c.name(), Some("apply" | "commit")));
            if !edits || applied || !chain_dropped(node, &chain) {
                continue;
            }
            cx.report(call.callee, "the preference changes are never applied")
                .note("end the chain with `apply()` or `commit()`")
                .emit();
        }
    }
}

/// The calls chained after `node`, innermost first: for `a.edit().putInt(k, 1).apply()` and
/// the `edit()` call, `putInt` and `apply`, with the outermost call last.
fn chain_after(node: SyntaxNode<'_>) -> Vec<Call<'_>> {
    let mut out = Vec::new();
    let mut current = node;
    while let Some(access) = current.parent().filter(|p| matches!(p.kind(), DOT_EXPR | SAFE_EXPR)) {
        let Some(call) = access.parent().and_then(Call::of).filter(|c| c.callee.id() == access.id()) else {
            break;
        };
        out.push(call);
        current = call.node;
    }
    out
}

/// Whether the outermost expression of a chain is dropped as a statement, so that nothing can
/// finish it later.
fn chain_dropped(node: SyntaxNode<'_>, chain: &[Call<'_>]) -> bool {
    let outer = chain.last().map_or(node, |c| c.node);
    is_discarded(outer)
}

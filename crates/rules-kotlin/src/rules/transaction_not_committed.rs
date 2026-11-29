use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `supportFragmentManager.beginTransaction().replace(R.id.content, screen)` prepares a
/// transaction and drops it: nothing changes on screen until it is committed. The `commit { ...
/// }` extension commits by itself.
pub(crate) struct TransactionNotCommitted(RuleInfo);

impl TransactionNotCommitted {
    pub(crate) fn new() -> Self {
        Self(info(
            "fragment-transaction-not-committed",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android"],
            "a fragment transaction is begun and never committed",
        ))
    }
}

impl Default for TransactionNotCommitted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TransactionNotCommitted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("beginTransaction") || call.arg_count() != 0 || call.receiver().is_none() {
                continue;
            }
            let chain = chain_after(node);
            let committed = chain.iter().any(|c| c.name().is_some_and(|n| n.starts_with("commit")));
            if committed || chain.is_empty() || !chain_dropped(node, &chain) {
                continue;
            }
            cx.report(call.callee, "the fragment transaction is never committed")
                .note("end the chain with `commit()`")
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

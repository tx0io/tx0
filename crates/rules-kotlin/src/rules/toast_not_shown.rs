use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `Toast.makeText(context, "Saved", Toast.LENGTH_SHORT)` only creates the toast; nothing
/// appears until `show()` is called on it. Reported is a `makeText` call whose result is
/// dropped as a statement without `show()` in its chain. The fix calls `show()` at the end
/// of the chain: a toast that is never shown does nothing, so nothing else can be meant.
pub(crate) struct ToastNotShown(RuleInfo);

impl ToastNotShown {
    pub(crate) fn new() -> Self {
        Self(info(
            "toast-not-shown",
            Tier::Default,
            Level::Warning,
            &["bug", "android"],
            "a `Toast` is made and never shown",
        ))
    }
}

impl Default for ToastNotShown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ToastNotShown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["makeText"]) {
            let node = call.node;
            if !call.receiver().is_some_and(|r| names(r, "Toast")) {
                continue;
            }
            let chain = chain_after(node);
            if chain.iter().any(|c| c.name() == Some("show")) || !chain_dropped(node, &chain) {
                continue;
            }
            let end = chain.last().map_or(node, |c| c.node).text_range().end;
            let edit = Edit { span: Span::new(end, end), replacement: ".show()".to_owned() };
            cx.report(call.callee, "the toast is made but never shown")
                .note("call `show()` on it")
                .fix(Applicability::Safe, "call `show()`", vec![edit])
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

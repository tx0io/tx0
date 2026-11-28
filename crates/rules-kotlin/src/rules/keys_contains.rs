use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `map.keys.contains(k)` and `k in map.keys` go through the key view; `containsKey(k)` asks
/// the map directly and reads better. For `values` there is `containsValue`.
pub(crate) struct KeysContains(RuleInfo);

impl KeysContains {
    pub(crate) fn new() -> Self {
        Self(info(
            "contains-on-map-view",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`keys.contains` or `values.contains` is called where the map answers directly",
        ))
    }
}

impl Default for KeysContains {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeysContains {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("contains") || call.arg_count() != 1 {
                continue;
            }
            if let Some(view) = call.receiver().and_then(map_view) {
                report(cx, node, view);
            }
        }
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| !matches!(op.kind(), IN_KW | NOT_IN)) {
                continue;
            }
            if let Some(view) = operands(node).and_then(|(_, right)| map_view(right)) {
                report(cx, node, view);
            }
        }
    }
}

/// `keys` or `values` when the node is `m.keys` or `m.values`.
fn map_view(node: tx0_syntax::SyntaxNode<'_>) -> Option<&'static str> {
    let node = unparen(node);
    if node.kind() != DOT_EXPR {
        return None;
    }
    match node.last_token().map(token_text) {
        Some("keys") => Some("keys"),
        Some("values") => Some("values"),
        _ => None,
    }
}

fn report(cx: &mut Context<'_>, node: tx0_syntax::SyntaxNode<'_>, view: &str) {
    let direct = if view == "keys" { "containsKey" } else { "containsValue" };
    cx.report(node, format!("the map answers this directly with `{direct}`"))
        .note(format!("`{view}` makes a view of the map only to search it"))
        .emit();
}

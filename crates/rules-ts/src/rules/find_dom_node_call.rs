use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// `findDOMNode` breaks the boundary of a component, only finds its first node, and does
/// not work in strict mode; React 19 removed it. A ref on the element gives the node.
///
/// Reported are calls of `findDOMNode`, alone or as a member of `ReactDOM`.
pub(crate) struct FindDomNodeCall(RuleInfo);

impl FindDomNodeCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "find-dom-node-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`findDOMNode` reaches into a component for its DOM node, which React has removed",
        ))
    }
}

impl Default for FindDomNodeCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FindDomNodeCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("findDOMNode") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::syntax::callee_name(call) == Some("findDOMNode") {
                cx.report(call, "`findDOMNode` is removed from React; a ref gives the DOM node").emit();
            }
        }
    }
}

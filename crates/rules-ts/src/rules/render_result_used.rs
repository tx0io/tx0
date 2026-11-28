use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::info;
use crate::syntax::{callee, discarded};

/// The legacy `ReactDOM.render` returns the root component instance, but only for class
/// components and only while rendering stays synchronous; with concurrent rendering the
/// value may be `null` or stale. A callback ref gives the instance reliably.
///
/// Reported are calls of `ReactDOM.render`, or of `render` imported from `react-dom`, whose
/// result is not discarded.
pub(crate) struct RenderResultUsed(RuleInfo);

impl RenderResultUsed {
    pub(crate) fn new() -> Self {
        Self(info(
            "render-result-used",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "code keeps what the legacy root render call returns",
        ))
    }
}

impl Default for RenderResultUsed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RenderResultUsed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("react-dom") && !text.contains("ReactDOM") {
            return;
        }
        let imports_render = cx.nodes_of(tx0_ts::kind::IMPORT_DECL).any(|d| {
            d.child_tokens().any(|t| {
                t.kind() == tx0_ts::kind::STRING && matches!(t.text(), b"'react-dom'" | b"\"react-dom\"")
            }) && d.descendants().any(|s| s.kind() == tx0_ts::kind::IMPORT_SPECIFIER && s.text() == b"render")
        });
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call) else { continue };
            let legacy = target.text() == b"ReactDOM.render"
                || (imports_render && target.kind() == NAME_REF && target.text() == b"render");
            if legacy
                && !discarded(call)
                && call.parent().is_some_and(|p| p.kind() != tx0_ts::kind::ARROW_FUNCTION)
            {
                cx.report(call, "the value of the legacy `ReactDOM.render` is used, which is unreliable")
                    .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, MEMBER_EXPR};

use super::info;

/// `ReactDOM.render`, `hydrate` and `unmountComponentAtNode` were replaced by
/// `createRoot` and `hydrateRoot`; `React.createFactory`, `React.PropTypes` and
/// `renderToNodeStream` are gone. Code using them breaks on upgrade and does not get
/// concurrent rendering.
///
/// Reported are calls of these functions through `ReactDOM`, `React` or
/// `ReactDOMServer`, and reads of `React.PropTypes`.
pub(crate) struct ReactApiGoneInV19(RuleInfo);

impl ReactApiGoneInV19 {
    pub(crate) fn new() -> Self {
        Self(info(
            "react-api-gone-in-v19",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "code calls a React API that React 18 deprecated or React 19 removed",
        ))
    }
}

impl Default for ReactApiGoneInV19 {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReactApiGoneInV19 {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("React") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let name = match target.text() {
                b"ReactDOM.render" => "ReactDOM.render",
                b"ReactDOM.hydrate" => "ReactDOM.hydrate",
                b"ReactDOM.unmountComponentAtNode" => "ReactDOM.unmountComponentAtNode",
                b"React.createFactory" => "React.createFactory",
                b"ReactDOMServer.renderToNodeStream" => "ReactDOMServer.renderToNodeStream",
                _ => continue,
            };
            cx.report(call, format!("`{name}` is deprecated since React 18 and removed in React 19")).emit();
        }
        for member in cx.nodes_of(MEMBER_EXPR) {
            if member.text() == b"React.PropTypes" {
                cx.report(member, "`React.PropTypes` is removed; the `prop-types` package replaces it")
                    .emit();
            }
        }
    }
}

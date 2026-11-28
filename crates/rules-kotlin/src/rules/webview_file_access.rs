use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `allowFileAccess`, `allowFileAccessFromFileURLs` and `allowUniversalAccessFromFileURLs` set
/// to `true` let content in the view read files of the app, and the last two let a loaded file
/// read other files or any origin, which a malicious page or file uses to steal data.
pub(crate) struct WebviewFileAccess(RuleInfo);

impl WebviewFileAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "webview-file-access",
            Tier::Recommended,
            Level::Warning,
            &["security", "android", "cwe-200"],
            "a `WebView` is allowed to read local files, or to let pages read them",
        ))
    }
}

impl Default for WebviewFileAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WebviewFileAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const SETTINGS: [&str; 3] =
            ["allowFileAccess", "allowFileAccessFromFileURLs", "allowUniversalAccessFromFileURLs"];
        for node in cx.nodes_of(ASSIGNMENT) {
            let Some((target, value)) = operands(node) else { continue };
            let Some(last) = target.last_token() else { continue };
            let name = token_text(last);
            if target.kind() == DOT_EXPR && SETTINGS.contains(&name) && is_literal(value, &[TRUE_KW]) {
                cx.report(node, format!("`{name}` lets web content read local files")).emit();
            }
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            let Some(setting) = name.strip_prefix("set") else { continue };
            let setting = format!(
                "{}{}",
                setting.get(..1).unwrap_or("").to_ascii_lowercase(),
                setting.get(1..).unwrap_or("")
            );
            if SETTINGS.contains(&setting.as_str())
                && call.args().first().is_some_and(|a| is_literal(*a, &[TRUE_KW]))
            {
                cx.report(node, format!("`{setting}` lets web content read local files")).emit();
            }
        }
    }
}

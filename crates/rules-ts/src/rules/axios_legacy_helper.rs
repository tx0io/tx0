use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// `axios.all` is `Promise.all` and `axios.spread` unpacks an array into arguments, which
/// destructuring does. Axios keeps them only for compatibility.
///
/// Reported are calls of `axios.all` and `axios.spread`.
pub(crate) struct AxiosLegacyHelper(RuleInfo);

impl AxiosLegacyHelper {
    pub(crate) fn new() -> Self {
        Self(info(
            "axios-legacy-helper",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`axios.all` or `axios.spread` is called, helpers that Axios deprecated for `Promise.all` and destructuring",
        ))
    }
}

impl Default for AxiosLegacyHelper {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AxiosLegacyHelper {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("axios.") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let replacement = match target.text() {
                b"axios.all" => "`Promise.all`",
                b"axios.spread" => "destructuring",
                _ => continue,
            };
            cx.report(call, format!("this deprecated Axios helper does what {replacement} does")).emit();
        }
    }
}

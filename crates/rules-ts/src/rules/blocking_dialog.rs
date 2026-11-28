use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};
use crate::scope::{Scopes, Target};

/// `alert`, `confirm` and `prompt` stop the page until the user answers a dialog that the
/// page cannot style, and browsers suppress them in some contexts. They are usually left
/// over from debugging or stand in for a proper dialog.
///
/// Reported are calls of these functions on `window` or as global names not declared in
/// the file.
pub(crate) struct BlockingDialog(RuleInfo);

impl BlockingDialog {
    pub(crate) fn new() -> Self {
        Self(info(
            "blocking-dialog",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`alert`, `confirm` or `prompt` opens a dialog that blocks the page",
        ))
    }
}

impl Default for BlockingDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockingDialog {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
            .tokens(&["alert", "confirm", "prompt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["alert", "confirm", "prompt"]) {
            let Some(callee) = calls::callee(call) else { continue };
            let global = match calls::receiver(call) {
                Some(receiver) => calls::path(receiver).is_some_and(|p| p == [b"window"]),
                None => matches!(scopes.resolve(callee), Target::Unknown),
            };
            if global {
                let name = String::from_utf8_lossy(calls::name(call).unwrap_or_default()).into_owned();
                cx.report(callee, format!("`{name}` blocks the page until the dialog is answered")).emit();
            }
        }
    }
}

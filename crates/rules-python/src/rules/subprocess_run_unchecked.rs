use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{callee, has_unpacked_keywords, keyword};
use crate::scope::Scopes;

use super::info;

/// `subprocess.run` returns the exit status of the command and raises nothing when it fails,
/// unless `check=True` is given. Without it a failed command is easy to miss; writing
/// `check=False` says that the status is handled by hand. Reported are calls of
/// `subprocess.run` without `check` and without `**kwargs`.
pub(crate) struct SubprocessRunUnchecked(RuleInfo);

impl SubprocessRunUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "subprocess-run-unchecked",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`subprocess.run` is called without `check`, so a failing command goes unnoticed",
        ))
    }
}

impl Default for SubprocessRunUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SubprocessRunUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if call.first_child().is_none_or(|c| !c.text().ends_with(b"run")) {
                continue;
            }
            if keyword(call, b"check").is_some() || has_unpacked_keywords(call) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee(scopes, call).as_deref() == Some("subprocess.run") {
                cx.report(call, "without `check=True` a failing command raises nothing").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::LABEL;

use super::info;
use crate::flow::routine_of;
use crate::syntax::{is_name_token, normalize};

/// A label that no `GOTO`, `EXIT`, `CONTINUE`, `LEAVE` or `END` names: it marks nothing and
/// may be left over from code that jumped to it.
pub(crate) struct UnusedLabel(RuleInfo);

impl UnusedLabel {
    pub(crate) fn new() -> Self {
        Self(info("unused-label", Tier::Strict, Level::Warning, &["smell"], "a label is never referred to"))
    }
}

impl Default for UnusedLabel {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLabel {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for label in cx.nodes_of(LABEL) {
            let Some(name) = label.child_tokens().find(|t| is_name_token(*t)) else { continue };
            let key = normalize(name.text());
            let scope = routine_of(label).unwrap_or_else(|| cx.tree().root());
            let used =
                scope.tokens().any(|t| t.id() != name.id() && is_name_token(t) && normalize(t.text()) == key);
            if !used {
                super::report(cx, label, format!("the label `{key}` is never used")).emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `user!!.name` throws `NullPointerException` when `user` is null, with nothing in the message
/// about why the value was expected. A safe call, an elvis with a clear error such as `?:
/// error("...")`, `requireNotNull` or a smart cast after a check says what was expected and
/// keeps the null case visible.
pub(crate) struct NotNullAssertion(RuleInfo);

impl NotNullAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-null-assertion",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`!!` turns a possible `null` into a `NullPointerException`",
        ))
    }
}

impl Default for NotNullAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotNullAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(POSTFIX_EXPR) {
            if node.last_token().is_none_or(|t| t.kind() != BANG2) {
                continue;
            }
            let Some(operand) = node.first_child() else { continue };
            cx.report(
                node,
                format!("`{}!!` throws `NullPointerException` if the value is null", one_line(operand)),
            )
            .note("handle the null case, or say why it cannot happen with `requireNotNull` or `checkNotNull`")
            .emit();
        }
    }
}

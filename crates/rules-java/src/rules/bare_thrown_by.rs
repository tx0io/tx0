use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::EXPR_STMT;

use super::support::calls_named;

/// `assertThatThrownBy(() -> parse(""))` only checks that something is thrown, including a
/// `NullPointerException` from a bug. Chaining `isInstanceOf` or `hasMessage` says which
/// failure is expected.
///
/// Reported is a statement that is only a call of `assertThatThrownBy`.
pub(crate) struct BareThrownBy(RuleInfo);

impl BareThrownBy {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-thrown-by",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`assertThatThrownBy` stands alone, so the test passes whatever exception is thrown",
        ))
    }
}

impl Default for BareThrownBy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareThrownBy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, _) in calls_named(cx, &["assertThatThrownBy"]) {
            if node.parent().is_some_and(|p| p.kind() == EXPR_STMT) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "any exception satisfies this assertion").emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSERT_STMT, DICT_EXPR, LIST_EXPR, SET_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{string_value, unparen};

/// `assert "user is logged in"`, `assert [x > 0]`: a non-empty string, list, set or dict
/// is always true, so the assertion never fails. Usually the condition was left out in
/// front of the message, as in `assert logged_in, "user is logged in"`.
///
/// Tuples are reported by another rule. Empty literals, which make the assertion always
/// fail on purpose, are left alone.
pub(crate) struct AssertAlwaysTrue(RuleInfo);

impl AssertAlwaysTrue {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-always-true",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion tests a non-empty string or display, which is always true",
        ))
    }
}

impl Default for AssertAlwaysTrue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertAlwaysTrue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSERT_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(test) = stmt.first_child().map(unparen) else { continue };
            let what = match test.kind() {
                k if k == STRING_LIT => {
                    // An f-string with fields is not empty either, when it has other text.
                    let non_empty = string_value(test).map_or(test.text().len() > 3, |v| !v.value.is_empty());
                    if !non_empty {
                        continue;
                    }
                    "a non-empty string"
                }
                k if [LIST_EXPR, SET_EXPR, DICT_EXPR].contains(&k) && test.first_child().is_some() => {
                    "a non-empty display"
                }
                _ => continue,
            };
            cx.report(test, format!("this assertion tests {what}, which is always true, so it never fails"))
                .note("write the condition first and the message after a comma")
                .emit();
        }
    }
}

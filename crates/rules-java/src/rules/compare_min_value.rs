use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::compare_subtraction::is_comparison_method;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{enclosing, unparen};
use crate::types::names_class;

/// `return Integer.MIN_VALUE;` from `compareTo` or `compare` breaks callers that reverse
/// the order by negating the result: `-Integer.MIN_VALUE` is `Integer.MIN_VALUE` again, so
/// the reversed comparison still says "less". Any negative number, such as `-1`, means
/// "less" just as well.
pub(crate) struct CompareMinValue(RuleInfo);

impl CompareMinValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-min-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a comparison method returns `Integer.MIN_VALUE`, which stays negative when negated",
        ))
    }
}

impl Default for CompareMinValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareMinValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen) else { continue };
            let min = value.kind() == tx0_java::kind::FIELD_ACCESS
                && value.last_token().is_some_and(|t| t.text() == b"MIN_VALUE")
                && value.first_child().is_some_and(|c| names_class(&scopes, c, "java.lang.Integer"));
            if !min {
                continue;
            }
            let method = enclosing(ret).find(|a| a.kind() == METHOD_DECL);
            if !method.is_some_and(is_comparison_method) {
                continue;
            }
            cx.report(value, "`Integer.MIN_VALUE` stays negative when a caller negates it")
                .note("return `-1` or another negative number that can be negated")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{keyword, method_call};
use crate::syntax::string_value;

use super::info;

/// Namespaces beginning with `AWS/` belong to AWS services; `put_metric_data` with such a
/// namespace fails with `InvalidParameterValue`. Custom metrics go in a namespace of their own.
pub(crate) struct CloudwatchReservedNamespace(RuleInfo);

impl CloudwatchReservedNamespace {
    pub(crate) fn new() -> Self {
        Self(info(
            "cloudwatch-reserved-namespace",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "custom CloudWatch metrics are published to a namespace starting with `AWS/`, which AWS reserves and rejects",
        ))
    }
}

impl Default for CloudwatchReservedNamespace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CloudwatchReservedNamespace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("AWS/") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"put_metric_data"))) {
                continue;
            }
            if let Some(namespace) = keyword(call, b"Namespace")
                .filter(|n| string_value(*n).is_some_and(|v| v.value.starts_with(b"AWS/")))
            {
                cx.report(namespace, "`AWS/` namespaces are reserved for AWS services").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_ENTRY, DICT_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, keyword};
use crate::syntax::{string_value, unparen};

use super::info;

/// Lambda sets `AWS_REGION`, `AWS_ACCESS_KEY_ID`, `_HANDLER`, `LAMBDA_TASK_ROOT` and other names
/// itself and rejects a deployment that tries to set them. Checked are the `environment`
/// dicts of `aws_lambda.Function` in AWS CDK code.
pub(crate) struct LambdaReservedEnvironment(RuleInfo);

impl LambdaReservedEnvironment {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-reserved-environment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an AWS Lambda function sets an environment variable whose name the Lambda runtime reserves",
        ))
    }
}

impl Default for LambdaReservedEnvironment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaReservedEnvironment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws_lambda") {
            return;
        }
        let mut scopes = None;
        let names = ["aws_cdk.aws_lambda.Function", "aws_cdk.aws_lambda_python_alpha.PythonFunction"];
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            let Some(env) = keyword(call, b"environment").map(unparen).filter(|e| e.kind() == DICT_EXPR)
            else {
                continue;
            };
            for entry in env.children().filter(|e| e.kind() == DICT_ENTRY) {
                let Some(key) = entry.first_child() else { continue };
                let Some(name) = string_value(key).and_then(|v| String::from_utf8(v.value).ok()) else {
                    continue;
                };
                if reserved(&name) {
                    cx.report(key, format!("Lambda reserves `{name}` and rejects setting it")).emit();
                }
            }
        }
    }
}

/// Whether the Lambda runtime reserves an environment variable name.
fn reserved(name: &str) -> bool {
    matches!(
        name,
        "_HANDLER"
            | "_X_AMZN_TRACE_ID"
            | "AWS_DEFAULT_REGION"
            | "AWS_REGION"
            | "AWS_EXECUTION_ENV"
            | "AWS_ACCESS_KEY"
            | "AWS_ACCESS_KEY_ID"
            | "AWS_SECRET_ACCESS_KEY"
            | "AWS_SESSION_TOKEN"
            | "LAMBDA_TASK_ROOT"
            | "LAMBDA_RUNTIME_DIR"
    ) || name.starts_with("AWS_LAMBDA_")
}

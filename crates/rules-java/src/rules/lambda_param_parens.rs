use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{LAMBDA_EXPR, NAME, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use super::support::has_comment;

/// `(item) -> item.size()` puts a single parameter without a type in parentheses that the
/// language does not need: `item -> item.size()` says the same. The fix removes them.
pub(crate) struct LambdaParamParens(RuleInfo);

impl LambdaParamParens {
    pub(crate) fn new() -> Self {
        Self(info(
            "lambda-param-parens",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the single untyped parameter of a lambda is put in parentheses",
        ))
    }
}

impl Default for LambdaParamParens {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LambdaParamParens {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LAMBDA_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            let Some(list) = lambda.child(PARAM_LIST) else { continue };
            let mut params = list.children();
            let (Some(param), None) = (params.next(), params.next()) else { continue };
            // An untyped parameter is a bare name.
            if param.kind() != PARAM
                || param.children().count() != 1
                || param.child(NAME).is_none()
                || has_comment(list)
            {
                continue;
            }
            found.push((list, param));
        }
        for (list, param) in found {
            let name = cx.text_of(param).to_owned();
            cx.report(list, format!("`({name})` needs no parentheses"))
                .fix(Applicability::Safe, "remove the parentheses", vec![replace(list, name)])
                .emit();
        }
    }
}

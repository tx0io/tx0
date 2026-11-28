use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::ARRAY_EXPR;

use super::{calls, info};
use crate::syntax::unparen;

/// A JSON web token with the algorithm `none` carries no signature. Issuing one lets anyone
/// forge tokens; accepting one in verification lets anyone forge tokens that pass.
///
/// Reported are calls of `sign` with the option `algorithm: "none"` and calls of `verify`
/// whose `algorithms` list contains `"none"`, in any case, as the `jsonwebtoken` package
/// and others take them.
pub(crate) struct JwtNoneAlgorithm(RuleInfo);

impl JwtNoneAlgorithm {
    pub(crate) fn new() -> Self {
        Self(info(
            "jwt-none-algorithm",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-347"],
            "a JSON web token is issued or accepted unsigned, with the algorithm `none`",
        ))
    }
}

impl Default for JwtNoneAlgorithm {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JwtNoneAlgorithm {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["sign", "verify"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["sign", "verify"]) {
            for arg in calls::args(call) {
                let single = calls::property(arg, "algorithm").filter(|a| is_none(*a));
                let listed =
                    calls::property(arg, "algorithms").map(unparen).filter(|a| a.kind() == ARRAY_EXPR);
                let listed = listed.and_then(|list| list.children().find(|a| is_none(*a)));
                if let Some(value) = single.or(listed) {
                    cx.report(value, "the algorithm `none` means the token is not signed").emit();
                }
            }
        }
    }
}

fn is_none(expr: SyntaxNode<'_>) -> bool {
    calls::string(expr).is_some_and(|s| s.eq_ignore_ascii_case("none"))
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR, BLOCK, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule};

use crate::api::classes_based_on;
use crate::defs::{name, own_nodes};

use super::info;

/// scikit-learn treats public attributes that end with an underscore, such as `coef_`, as the
/// result of `fit`; `check_is_fitted` looks for them. Setting one in `__init__` makes an
/// unfitted estimator look fitted, and `clone` drops it because it is not a parameter.
pub(crate) struct EstimatorInitSetsFittedAttribute(RuleInfo);

impl EstimatorInitSetsFittedAttribute {
    pub(crate) fn new() -> Self {
        Self(info(
            "estimator-init-sets-fitted-attribute",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a scikit-learn estimator's `__init__` sets an attribute ending in `_`, which marks fitted state",
        ))
    }
}

impl Default for EstimatorInitSetsFittedAttribute {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EstimatorInitSetsFittedAttribute {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("BaseEstimator") {
            return;
        }
        let mut scopes = None;
        for class in classes_based_on(cx, &mut scopes, &["sklearn.base.BaseEstimator"]) {
            let Some(body) = class.child(BLOCK) else { continue };
            let Some(init) =
                body.children().find(|c| c.kind() == FUNCTION_DEF && name(*c) == Some(b"__init__"))
            else {
                continue;
            };
            let targets: Vec<_> = own_nodes(init)
                .filter(|n| n.kind() == ATTRIBUTE_EXPR)
                .filter(|n| {
                    n.parent().is_some_and(|p| p.kind() == ASSIGN_STMT && p.children().last() != Some(*n))
                })
                .collect();
            for target in targets {
                let on_self = target.first_child().is_some_and(|r| r.text() == b"self");
                let Some(attr) = target.child_token(IDENT).map(tx0_syntax::SyntaxToken::text) else {
                    continue;
                };
                if on_self && attr.ends_with(b"_") && !attr.starts_with(b"_") {
                    cx.report(
                        target,
                        "an attribute ending in `_` set in `__init__` makes the estimator look fitted",
                    )
                    .emit();
                }
            }
        }
    }
}

use tx0_c::kind::SIZEOF_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `sizeof(sizeof(buf))`: the inner `sizeof` is a `size_t`, so the whole is the size of
/// `size_t`, 4 or 8, whatever `buf` is.
pub(crate) struct NestedSizeof(RuleInfo);

impl NestedSizeof {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-sizeof",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`sizeof` is applied to the result of another `sizeof`",
        ))
    }
}

impl Default for NestedSizeof {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedSizeof {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SIZEOF_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for outer in cx.nodes_of(SIZEOF_EXPR) {
            let Some(inner) = outer.first_child().map(unparen) else { continue };
            if inner.kind() != SIZEOF_EXPR || !as_written(&scopes, outer) {
                continue;
            }
            cx.report(outer, "`sizeof` of a `sizeof` is the size of `size_t`")
                .note("the inner `sizeof` already gives the size that was probably meant")
                .emit();
        }
    }
}

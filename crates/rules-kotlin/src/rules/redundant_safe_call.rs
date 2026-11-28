use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `"text"?.length` or `name?.length` for a `val name: String` checks for a null that cannot
/// occur. The result has a nullable type for no reason, which spreads `?.` and `?:` to the code
/// that uses it. A value counts as never null as for `redundant-not-null-assertion`.
pub(crate) struct RedundantSafeCall(RuleInfo);

impl RedundantSafeCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-safe-call",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`?.` is used on a value that can never be null",
        ))
    }
}

impl Default for RedundantSafeCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantSafeCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(SAFE_EXPR) {
            let Some(receiver) = node.first_child() else { continue };
            let Some(dot) = node.child_token(SAFE_DOT) else { continue };
            if !never_null(&scopes, receiver) {
                continue;
            }
            let range = dot.text_range();
            cx.report(node, format!("`{}` can never be null, so `?.` checks nothing", one_line(receiver)))
                .fix(
                    Applicability::Safe,
                    "use `.`",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: ".".to_owned() }],
                )
                .emit();
        }
    }
}

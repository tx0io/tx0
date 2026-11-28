use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{WITH_KW, WITH_STMT};

use super::info;
use crate::syntax::token_span;

/// `with (obj) { x = 1; }`: whether `x` is a property of `obj` or a variable outside
/// depends on the object at run time, so neither a reader nor a tool can tell what a name
/// refers to. The statement is a syntax error in strict code and in modules.
pub(crate) struct DynamicScopeWith(RuleInfo);

impl DynamicScopeWith {
    pub(crate) fn new() -> Self {
        Self(info(
            "dynamic-scope-with",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "names inside `with (obj)` resolve against an object at run time",
        ))
    }
}

impl Default for DynamicScopeWith {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DynamicScopeWith {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[WITH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(WITH_STMT) {
            let Some(keyword) = stmt.child_token(WITH_KW) else { continue };
            cx.report_span(
                token_span(keyword),
                crate::symbol(stmt),
                "`with` hides what the names inside refer to",
            )
            .note("name the object explicitly, or copy it to a short variable")
            .emit();
        }
    }
}

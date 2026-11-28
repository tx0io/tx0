use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// An empty function that overrides nothing does nothing for its callers. If that is the
/// point, a comment says so; otherwise it is unfinished.
pub(crate) struct EmptyFunctionBody(RuleInfo);

impl EmptyFunctionBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-function-body",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function that is neither an override nor open has an empty body and no comment",
        ))
    }
}

impl Default for EmptyFunctionBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyFunctionBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if [OVERRIDE_KW, OPEN_KW, ABSTRACT_KW, ACTUAL_KW, EXPECT_KW]
                .iter()
                .any(|k| has_modifier(decl, *k))
                || enclosing_class(decl).is_some_and(|c| c.child_token(INTERFACE_KW).is_some())
            {
                continue;
            }
            let Some(body) = decl.child(BLOCK) else { continue };
            if body.children().next().is_some()
                || body.tokens().any(|t| {
                    t.leading_trivia().any(|p| matches!(p.kind(), LINE_COMMENT | BLOCK_COMMENT | DOC_COMMENT))
                })
            {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("`{}` has an empty body", text(name)))
                .note("implement it, or say in a comment why it does nothing")
                .emit();
        }
    }
}

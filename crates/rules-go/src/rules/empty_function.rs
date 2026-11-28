use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::after_comment;

/// `func (s *Store) Flush() {}`: an empty body may be a method that must exist to satisfy
/// an interface, or work that was never written. A comment inside says which, so readers
/// need not guess, and a body that was meant to be written does not go unnoticed.
///
/// Functions and methods with a body that has no statements and no comment are reported.
/// Function declarations without a body, which are implemented elsewhere, are not.
pub(crate) struct EmptyFunction(RuleInfo);

impl EmptyFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-function",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function has an empty body without a comment that says why",
        ))
    }
}

impl Default for EmptyFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(body) = function.child(BLOCK) else { continue };
            if body.children().next().is_some() || body.last_token().is_none_or(after_comment) {
                continue;
            }
            // A comment right after the opening brace on the same line is a leading comment of
            // the closing brace too, so the check above covers it.
            let Some(name) = function.child_token(IDENT) else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(body, format!("`{shown}` has an empty body"))
                .note("say in a comment why it does nothing, or write what it should do")
                .emit();
        }
    }
}

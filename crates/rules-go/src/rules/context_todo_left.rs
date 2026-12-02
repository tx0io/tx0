use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_DECL, IDENT, PACKAGE_CLAUSE};
use tx0_rule::{Context, Rule, Triggers};

use super::fresh_context_with_parameter::context_param;
use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `context.TODO()` is a placeholder: its documentation reserves it for code where it is
/// not yet clear which context to use, or where the surrounding function does not take
/// one yet. Left in library code, it cuts the work off from the cancellation and the
/// deadlines of its callers, and the function should take a `context.Context` instead.
///
/// Reported is a call of `TODO` of `context`, resolved through the imports, outside test
/// files and outside the package `main`, in a function that has no context parameter of
/// its own (which `fresh-context-with-parameter` reports).
pub(crate) struct ContextTodoLeft(RuleInfo);

impl ContextTodoLeft {
    pub(crate) fn new() -> Self {
        Self(info(
            "context-todo-left",
            Tier::All,
            Level::Note,
            &["smell"],
            "`context.TODO()` is left in library code, where the caller's context belongs",
        ))
    }
}

impl Default for ContextTodoLeft {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContextTodoLeft {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["TODO()"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if cx.path().ends_with("_test.go") || !scope::imports(tree, b"context") {
            return;
        }
        let package = tree.root().child(PACKAGE_CLAUSE).and_then(|p| p.child_token(IDENT));
        if package.is_none_or(|p| p.text() == b"main") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"context", b"TODO")) {
                continue;
            }
            let function = call.ancestors().find(|f| f.kind() == FUNC_DECL);
            if function.is_some_and(|f| context_param(&scopes, f).is_some()) {
                continue;
            }
            cx.report(call, "`context.TODO()` is a placeholder for a context the function does not take yet")
                .note("take a `context.Context` parameter and pass it on")
                .emit();
        }
    }
}

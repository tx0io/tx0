use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, PARAM_DECL, PARAM_LIST, POINTER_TYPE, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};

/// `func Fetch(url string, ctx context.Context)`: Go code passes the context first, as the
/// `context` package documents and the standard library does throughout, so readers and
/// tools look for it there.
///
/// The function or method must have a parameter of type `context.Context`, resolved
/// through the imports of the file, that is not its first. Test helpers that take a
/// `*testing.T`, `*testing.B` or `testing.TB` first are left alone, since those come first
/// by their own convention.
pub(crate) struct ContextNotFirst(RuleInfo);

impl ContextNotFirst {
    pub(crate) fn new() -> Self {
        Self(info(
            "context-not-first",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function takes a `context.Context` after other parameters",
        ))
    }
}

impl Default for ContextNotFirst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContextNotFirst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL]).imports(&["context"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"context") {
            return;
        }
        let scopes = Scopes::of(cx);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(params) = function.child(PARAM_LIST) else { continue };
            let decls: Vec<_> = params.children().filter(|p| p.kind() == PARAM_DECL).collect();
            let is_context = |p: tx0_syntax::SyntaxNode<'_>| {
                p.child(TYPE_NAME).is_some_and(|t| scopes.imported(t) == Some((b"context", b"Context")))
            };
            let is_testing = |p: tx0_syntax::SyntaxNode<'_>| {
                let ty =
                    p.child(POINTER_TYPE).and_then(|t| t.child(TYPE_NAME)).or_else(|| p.child(TYPE_NAME));
                ty.and_then(|t| scopes.imported(t)).is_some_and(|(package, _)| package == b"testing")
            };
            let Some(at) = decls.iter().position(|p| is_context(*p)) else { continue };
            if at == 0 || decls.first().is_some_and(|p| is_testing(*p)) {
                continue;
            }
            cx.report(decls[at], "the context is not the first parameter")
                .note("Go code passes the context first")
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `func (s *Store) Load(ctx context.Context) { ... s.db.QueryContext(context.Background(),
/// q) }`: the new context does not end when the caller's does, so cancellation and
/// deadlines stop at this function and the work goes on after the caller gave up. The
/// context parameter was usually meant.
///
/// The function must have a parameter of type `context.Context` that is not the blank
/// identifier, and call `Background` or `TODO` of `context` in its own body or in a
/// function literal inside it. Work that must outlive the caller, such as cleanup after a
/// cancellation, is a deliberate use; `context.WithoutCancel(ctx)` says so and keeps the
/// values of the context.
pub(crate) struct FreshContextWithParameter(RuleInfo);

impl FreshContextWithParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "fresh-context-with-parameter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function that is given a context starts a new one with `context.Background()` or `context.TODO()`",
        ))
    }
}

impl Default for FreshContextWithParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FreshContextWithParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["context"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"context") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"context", function @ (b"Background" | b"TODO"))) = called(&scopes, call) else {
                continue;
            };
            let Some(param) =
                call.ancestors().find(|f| f.kind() == FUNC_DECL).and_then(|f| context_param(&scopes, f))
            else {
                continue;
            };
            let function = String::from_utf8_lossy(function);
            cx.report(call, format!("`context.{function}()` ignores the context parameter `{param}`"))
                .note(format!("pass `{param}`, or `context.WithoutCancel({param})` for work that must outlive the caller"))
                .emit();
        }
    }
}

/// The name of the first parameter of type `context.Context` of a function declaration.
pub(super) fn context_param(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> Option<String> {
    let params = function.child(PARAM_LIST)?;
    params.children().filter(|p| p.kind() == PARAM_DECL).find_map(|p| {
        let ty = p.child(TYPE_NAME)?;
        if scopes.imported(ty) != Some((b"context", b"Context")) {
            return None;
        }
        let name = p.child_tokens().find(|t| t.kind() == IDENT && t.text() != b"_")?;
        Some(String::from_utf8_lossy(name.text()).into_owned())
    })
}

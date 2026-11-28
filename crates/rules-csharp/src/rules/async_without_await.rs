use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{IDENT, LOCAL_FUNCTION, METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{body, enclosing_body, has_word_modifier, name_text};

use super::info;

/// An `async` method without `await` runs to its end on the caller's thread and wraps its
/// result in a task; the keyword adds a state machine and catches exceptions into the task
/// without making anything asynchronous. Either an `await` is missing, or the method can drop
/// `async` and return `Task.FromResult` or `Task.CompletedTask`. `await foreach` and `await
/// using` count as awaits; awaits inside nested lambdas do not.
pub(crate) struct AsyncWithoutAwait(RuleInfo);

impl AsyncWithoutAwait {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-without-await",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a method is declared `async` but never awaits, so it runs synchronously and pays for a state machine",
        ))
    }
}

impl Default for AsyncWithoutAwait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncWithoutAwait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["async"]) {
            return;
        }
        for decl in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)) {
            if !has_word_modifier(decl, "async") {
                continue;
            }
            let Some(code) = body(decl) else { continue };
            if awaits(decl, code) {
                continue;
            }
            let name = name_text(decl);
            cx.report(decl.child(NAME).unwrap_or(decl), format!("`{name}` is `async` but never awaits"))
                .emit();
        }
    }
}

fn awaits(decl: SyntaxNode<'_>, code: SyntaxNode<'_>) -> bool {
    code.tokens().any(|t| {
        t.kind() == IDENT
            && t.text() == b"await"
            && enclosing_body(t.parent()).is_some_and(|b| b.id() == decl.id())
    })
}

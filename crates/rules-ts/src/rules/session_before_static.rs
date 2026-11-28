use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee, member, same_tokens, unparen};

/// Express runs middleware in the order of `app.use`. Session middleware placed before
/// `express.static` loads or creates a session, and sets its cookie, for every image,
/// script and stylesheet, which costs a store lookup per asset and makes responses
/// uncacheable for shared caches.
///
/// Reported are `use` calls given `express.static(...)` that come after a `use` call on the
/// same object given `session(...)`.
pub(crate) struct SessionBeforeStatic(RuleInfo);

impl SessionBeforeStatic {
    pub(crate) fn new() -> Self {
        Self(info(
            "session-before-static",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "session middleware is installed before the static file handler, so every asset request carries a session",
        ))
    }
}

impl Default for SessionBeforeStatic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SessionBeforeStatic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("session") || !cx.text().contains("static") {
            return;
        }
        let mut sessions: Vec<tx0_syntax::SyntaxNode<'_>> = Vec::new();
        let mut uses: Vec<_> = cx
            .nodes_of(CALL_EXPR)
            .filter(|c| callee(*c).and_then(member).is_some_and(|(_, n)| n == "use"))
            .collect();
        uses.sort_by_key(|c| c.text_range().start);
        for call in uses {
            let Some((object, _)) = callee(call).and_then(member) else { continue };
            let args: Vec<_> = arguments(call).into_iter().map(unparen).collect();
            let called = |name: &[u8]| {
                args.iter().any(|a| a.kind() == CALL_EXPR && callee(*a).is_some_and(|c| c.text() == name))
            };
            if called(b"session") || called(b"expressSession") || called(b"cookieSession") {
                sessions.push(object);
            } else if called(b"express.static") && sessions.iter().any(|s| same_tokens(*s, object)) {
                cx.report(
                    call,
                    "static files are served after the session middleware, so each asset loads a session",
                )
                .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, is_nil};

/// `context.WithValue(ctx, nil, user)`: a context value needs a key to be found by, and
/// `WithValue` panics when the key is nil. A key of an unexported type of the package was
/// meant.
///
/// Reported is a call of `context.WithValue` whose key is the predeclared `nil`.
pub(crate) struct NilContextKey(RuleInfo);

impl NilContextKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-context-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`context.WithValue` is given a nil key, which panics",
        ))
    }
}

impl Default for NilContextKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NilContextKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"context") || !cx.text().contains("WithValue(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"context", b"WithValue")) {
                continue;
            }
            let Some(&key) = arguments(call).get(1) else { continue };
            if is_nil(&scopes, key) {
                cx.report(key, "a nil key makes `context.WithValue` panic").emit();
            }
        }
    }
}

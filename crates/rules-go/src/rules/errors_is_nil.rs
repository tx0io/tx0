use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, is_nil};

/// `errors.Is(err, nil)` is true exactly when `err` is nil, which `err == nil` says without
/// suggesting that a chain is searched. It often stands where a sentinel was meant.
///
/// Reported is a call of `errors.Is` whose second argument is the predeclared `nil`.
pub(crate) struct ErrorsIsNil(RuleInfo);

impl ErrorsIsNil {
    pub(crate) fn new() -> Self {
        Self(info(
            "errors-is-nil",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`errors.Is` is asked whether an error is nil",
        ))
    }
}

impl Default for ErrorsIsNil {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorsIsNil {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"errors") || !cx.text().contains("nil)") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"errors", b"Is")) {
                continue;
            }
            let [_, target] = arguments(call)[..] else { continue };
            if is_nil(&scopes, target) {
                cx.report(call, "`errors.Is(err, nil)` is only `err == nil`")
                    .note("compare with nil directly, or pass the sentinel that was meant")
                    .emit();
            }
        }
    }
}

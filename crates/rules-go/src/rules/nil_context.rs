use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, is_nil};

/// `context.WithTimeout(nil, d)`: the functions of `context` that derive a new context
/// panic when the parent is nil. A function without a context of its own to pass starts
/// from `context.Background()` or, while the right one is not yet known,
/// `context.TODO()`.
///
/// The first argument must be the literal `nil` and the function one of `context`, resolved
/// through the imports of the file.
pub(crate) struct NilContext(RuleInfo);

impl NilContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-context",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`nil` is passed as the parent context to a function of `context`, which panics",
        ))
    }
}

impl Default for NilContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NilContext {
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
            let Some((b"context", function)) = called(&scopes, call) else { continue };
            let function = String::from_utf8_lossy(function).into_owned();
            if !DERIVING.contains(&function.as_str()) {
                continue;
            }
            let Some(parent) = arguments(call).first().copied().filter(|a| is_nil(&scopes, *a)) else {
                continue;
            };
            cx.report(parent, format!("`context.{function}` panics with a nil parent"))
                .note("start from `context.Background()` or `context.TODO()`")
                .emit();
        }
    }
}

/// The functions of `context` that derive a context from a parent.
const DERIVING: [&str; 9] = [
    "AfterFunc",
    "WithCancel",
    "WithCancelCause",
    "WithDeadline",
    "WithDeadlineCause",
    "WithTimeout",
    "WithTimeoutCause",
    "WithValue",
    "WithoutCancel",
];

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, IF_STMT, INSTANCEOF_KW, NEW_EXPR, THROW_STMT, TYPEOF_KW};

use super::info;
use crate::syntax::callee;

/// When code checks the type of a value and throws, a `TypeError` tells callers that a
/// value of the wrong type was passed, and lets them catch that case apart from others.
/// A plain `Error` hides it.
///
/// Reported are `throw new Error(...)` statements that are the body of an `if` whose
/// condition tests `typeof` or `instanceof`.
pub(crate) struct TypeGuardThrowsPlainError(RuleInfo);

impl TypeGuardThrowsPlainError {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-guard-throws-plain-error",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a type check throws a plain `Error` where a `TypeError` says what went wrong",
        ))
    }
}

impl Default for TypeGuardThrowsPlainError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeGuardThrowsPlainError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("throw new Error") {
            return;
        }
        for throw in cx.nodes_of(THROW_STMT) {
            let Some(error) = throw
                .first_child()
                .filter(|e| e.kind() == NEW_EXPR && callee(*e).is_some_and(|c| c.text() == b"Error"))
            else {
                continue;
            };
            let mut node = throw;
            if node.parent().is_some_and(|p| p.kind() == BLOCK && p.children().count() == 1) {
                node = node.parent().expect("checked");
            }
            let Some(statement) = node.parent().filter(|p| p.kind() == IF_STMT) else { continue };
            let Some(condition) = statement.first_child() else { continue };
            if condition.tokens().any(|t| t.kind() == TYPEOF_KW || t.kind() == INSTANCEOF_KW) {
                cx.report(error, "this follows a type check, where a `TypeError` says what went wrong")
                    .emit();
            }
        }
    }
}

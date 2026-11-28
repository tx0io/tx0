use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, testing};

/// `expect(fn).toThrow()` passes for any exception, including a `TypeError` from a bug in
/// the test itself. Naming the error class or message makes the test check what it means
/// to.
///
/// Reported are `toThrow` and `toThrowError` matchers without arguments, Chai's `throw`
/// without arguments, and `assert.throws` and `assert.rejects` with a single argument.
pub(crate) struct ThrowAssertionWithoutError(RuleInfo);

impl ThrowAssertionWithoutError {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-assertion-without-error",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an assertion that code throws accepts any error, not the one expected",
        ))
    }
}

impl Default for ThrowAssertionWithoutError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowAssertionWithoutError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            if found.negated()
                || !matches!(found.matcher(), Some("toThrow" | "toThrowError" | "throw" | "throws"))
            {
                continue;
            }
            if found.matcher_call.is_some() && found.matcher_args().is_empty() {
                cx.report(found.end, "this accepts any error, not only the expected one").emit();
            }
        }
        if !cx.text().contains("assert") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if matches!(target.text(), b"assert.throws" | b"assert.rejects")
                && crate::syntax::arguments(call).len() == 1
            {
                cx.report(call, "this accepts any error, not only the expected one").emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, testing};
use crate::syntax::{arguments, may_vary, same_tokens};

/// `expect(a).toBe(a)` or `assert.equal(x, x)` passes whatever the value is. One of the two
/// sides was meant to be something else, usually the expected value.
///
/// Reported are `expect(x)` with `toBe`, `toEqual` or `toStrictEqual` of the same
/// expression, and `assert` comparisons of the same expression, when the expression calls
/// nothing.
pub(crate) struct AssertionComparesValueToItself(RuleInfo);

impl AssertionComparesValueToItself {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-compares-value-to-itself",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion compares a value with itself, so it always passes",
        ))
    }
}

impl Default for AssertionComparesValueToItself {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionComparesValueToItself {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            let Some(subject) = found.subject else { continue };
            if !matches!(found.matcher(), Some("toBe" | "toEqual" | "toStrictEqual")) {
                continue;
            }
            let args = found.matcher_args();
            if args.first().is_some_and(|a| same_tokens(*a, subject))
                && !may_vary(subject)
                && crate::syntax::constant(subject).is_none()
            {
                cx.report(found.end, "this assertion compares a value with itself").emit();
            }
        }
        if !cx.text().contains("assert") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if !matches!(
                target.text(),
                b"assert.equal" | b"assert.strictEqual" | b"assert.deepEqual" | b"assert.deepStrictEqual"
            ) {
                continue;
            }
            let args = arguments(call);
            if args.len() >= 2
                && same_tokens(args[0], args[1])
                && !may_vary(args[0])
                && crate::syntax::constant(args[0]).is_none()
            {
                cx.report(call, "this assertion compares a value with itself").emit();
            }
        }
    }
}

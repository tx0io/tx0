use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::{info, testing};
use crate::syntax::{arguments, constant};

/// `expect(true).toBe(true)` and `assert(true)` pass always, and `expect(1).toBe(2)` fails
/// always. Such assertions are placeholders or leftovers and test nothing.
///
/// Reported are `expect(literal)` with a matcher whose argument is a literal or that takes
/// none, and `assert`, `assert.ok`, `assert.equal` and `assert.strictEqual` whose arguments
/// are all literals. `assert(false)`, the usual mark of code that must not be reached, is
/// left alone.
pub(crate) struct LiteralOnlyAssertion(RuleInfo);

impl LiteralOnlyAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-only-assertion",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion checks a literal against a literal, so its outcome never depends on the code under test",
        ))
    }
}

impl Default for LiteralOnlyAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralOnlyAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            let Some(subject) = found.subject else { continue };
            if constant(subject).is_none() || found.matcher_call.is_none() {
                continue;
            }
            if found.matcher().is_some_and(|m| m.starts_with("toThrow") || m.starts_with("toHaveBeen")) {
                continue;
            }
            let args = found.matcher_args();
            if args.iter().all(|a| constant(*a).is_some()) {
                cx.report(found.end, "this assertion compares literals and never depends on the code").emit();
            }
        }
        if !cx.text().contains("assert") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let assert = (target.kind() == NAME_REF && target.text() == b"assert")
                || matches!(
                    target.text(),
                    b"assert.ok" | b"assert.equal" | b"assert.strictEqual" | b"assert.isTrue"
                );
            let args = arguments(call);
            let literal_args = match args.as_slice() {
                [a] => constant(*a).is_some_and(|c| {
                    !matches!(
                        c,
                        crate::syntax::Constant::Bool(false)
                            | crate::syntax::Constant::Null
                            | crate::syntax::Constant::Number(0.0)
                    )
                }),
                [a, b, ..] => {
                    constant(*a).is_some()
                        && constant(*b).is_some()
                        && target.text() != b"assert"
                        && target.text() != b"assert.ok"
                        && target.text() != b"assert.isTrue"
                }
                [] => false,
            };
            if assert && literal_args {
                cx.report(call, "this assertion compares literals and never depends on the code").emit();
            }
        }
    }
}

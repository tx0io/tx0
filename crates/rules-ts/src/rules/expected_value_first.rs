use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, testing};
use crate::syntax::{arguments, constant};

/// Node's `assert.equal(actual, expected)` and Jest's `expect(actual).toBe(expected)` take
/// the value under test first. With a literal in that place, a failure reports the literal
/// as what the code produced and the real result as what was expected.
///
/// Reported are `assert` comparisons whose first argument is a literal and second is not,
/// and `expect(literal)` followed by `toBe`, `toEqual` or `toStrictEqual` of a value that is
/// not a literal.
pub(crate) struct ExpectedValueFirst(RuleInfo);

impl ExpectedValueFirst {
    pub(crate) fn new() -> Self {
        Self(info(
            "expected-value-first",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an assertion gets the expected literal where it takes the actual value, so failures read backwards",
        ))
    }
}

impl Default for ExpectedValueFirst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExpectedValueFirst {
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
            if constant(subject).is_some() && args.first().is_some_and(|a| constant(*a).is_none()) {
                cx.report(subject, "the expected literal is given where the actual value goes").emit();
            }
        }
        if !cx.text().contains("assert") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if !matches!(
                target.text(),
                b"assert.equal"
                    | b"assert.strictEqual"
                    | b"assert.deepEqual"
                    | b"assert.deepStrictEqual"
                    | b"assert.notEqual"
                    | b"assert.notStrictEqual"
            ) {
                continue;
            }
            let args = arguments(call);
            if args.len() >= 2 && constant(args[0]).is_some() && constant(args[1]).is_none() {
                cx.report(args[0], "the expected literal is given where the actual value goes").emit();
            }
        }
    }
}

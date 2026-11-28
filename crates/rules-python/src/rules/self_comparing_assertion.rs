use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{Args, method_call};
use crate::syntax::{may_vary, same_tokens};

use super::info;

/// `self.assertEqual(x, x)` passes for any `x` (and `assertNotEqual(x, x)` fails for any), so the
/// test checks nothing about the code under test. Usually one side was meant to be the
/// expected value. Expressions that call functions are left alone, as two calls may differ.
/// Tests of `__eq__` itself compare a value with itself on purpose, which is why the rule
/// is not on by default.
pub(crate) struct SelfComparingAssertion(RuleInfo);

impl SelfComparingAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-comparing-assertion",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `unittest` assertion is given the same expression twice, so it checks nothing",
        ))
    }
}

impl Default for SelfComparingAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfComparingAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("self.assert") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            let compares = matches!(
                method,
                b"assertEqual"
                    | b"assertNotEqual"
                    | b"assertIs"
                    | b"assertIsNot"
                    | b"assertAlmostEqual"
                    | b"assertNotAlmostEqual"
                    | b"assertGreater"
                    | b"assertLess"
                    | b"assertGreaterEqual"
                    | b"assertLessEqual"
                    | b"assertCountEqual"
                    | b"assertListEqual"
                    | b"assertDictEqual"
                    | b"assertSetEqual"
                    | b"assertTupleEqual"
            );
            if receiver.text() != b"self" || !compares {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if let [a, b, ..] = args.positional.as_slice()
                && same_tokens(*a, *b)
                && !may_vary(*a)
            {
                cx.report(call, "both arguments of this assertion are the same expression").emit();
            }
        }
    }
}

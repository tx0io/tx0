use crate::syntax::{calls_named, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Assert.Equal` and `Assert.AreEqual` take the expected value first and the actual value
/// second, and their failure messages say so. With a literal in the second place, a failure
/// reads "expected 42, actual 5" when the code produced 42. The rule reports a literal second
/// argument when the first is not a literal.
pub(crate) struct ExpectedValueSecond(RuleInfo);

impl ExpectedValueSecond {
    pub(crate) fn new() -> Self {
        Self(info(
            "expected-value-second",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an equality assertion gets the literal expected value as its second argument, so failures report expected and actual swapped",
        ))
    }
}

impl Default for ExpectedValueSecond {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExpectedValueSecond {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Equal", "AreEqual", "NotEqual", "AreNotEqual", "StrictEqual"]) {
            if !call.receiver_is(&["Assert", "Xunit.Assert", "ClassicAssert"]) {
                continue;
            }
            let args: Vec<_> = call.arguments().map(unparen).collect();
            if args.len() < 2 {
                continue;
            }
            let literal = |n: tx0_syntax::SyntaxNode<'_>| n.kind() == tx0_csharp::kind::LITERAL;
            if literal(args[1]) && !literal(args[0]) {
                cx.report(args[1], "the expected value is passed second")
                    .note("pass the expected value first")
                    .emit();
            }
        }
    }
}

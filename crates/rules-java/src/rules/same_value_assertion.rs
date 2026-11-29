use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, same_tokens, unparen};

/// `assertEquals(result, result)` and `assertThat(total).isEqualTo(total)` always pass, so
/// the test checks nothing: one side was meant to be the expected value.
///
/// Reported is `assertEquals`, `assertNotEquals`, `assertSame`, `assertNotSame` or
/// `assertArrayEquals` whose two compared arguments are the same expression without calls,
/// which could give a new value each time, and
/// `assertThat(x)` followed by `isEqualTo(x)`, `isSameAs(x)` or `isNotEqualTo(x)`.
pub(crate) struct SameValueAssertion(RuleInfo);

impl SameValueAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "same-value-assertion",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an assertion compares a value with itself, so it can never fail",
        ))
    }
}

impl Default for SameValueAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SameValueAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let junit = ["assertEquals", "assertNotEquals", "assertSame", "assertNotSame", "assertArrayEquals"];
        for (node, call) in calls_named(cx, &junit) {
            let args: Vec<_> = call.arguments().collect();
            let pair = match args.len() {
                3 if super::support::is_string_literal(args[0]) => Some((args[1], args[2])),
                2 | 3 => Some((args[0], args[1])),
                _ => None,
            };
            if let Some((a, b)) = pair
                && same_tokens(a, b)
                && unparen(a).kind() != tx0_java::kind::LITERAL
                && !crate::syntax::may_vary(a)
            {
                found.push((node, "both sides of this assertion are the same expression"));
            }
        }
        for (node, call) in calls_named(cx, &["isEqualTo", "isSameAs", "isNotEqualTo"]) {
            let Some(arg) = call.arguments().next().filter(|_| call.arg_count() == 1) else { continue };
            let Some(subject) = call.receiver.and_then(|r| Call::of(unparen(r))) else { continue };
            if subject.named("assertThat")
                && subject.arg_count() == 1
                && subject.arguments().next().is_some_and(|s| same_tokens(s, arg))
                && unparen(arg).kind() != tx0_java::kind::LITERAL
                && !crate::syntax::may_vary(arg)
            {
                found.push((node, "both sides of this assertion are the same expression"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

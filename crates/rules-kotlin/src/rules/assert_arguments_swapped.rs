use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `JUnit` and `kotlin.test` take the expected value first: `assertEquals(expected, actual)`.
/// With a literal second, the message of a failure calls the computed value expected and
/// the literal actual, which misleads the reader.
pub(crate) struct AssertArgumentsSwapped(RuleInfo);

impl AssertArgumentsSwapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-arguments-swapped",
            Tier::Recommended,
            Level::Warning,
            &["test"],
            "`assertEquals` gets the literal expected value second, so a failure reports the values the wrong way round",
        ))
    }
}

impl Default for AssertArgumentsSwapped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertArgumentsSwapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if !matches!(call.name(), Some("assertEquals" | "assertNotEquals" | "assertSame"))
                || call.arg_count() < 2
            {
                continue;
            }
            if call
                .node
                .child(ARG_LIST)
                .is_some_and(|l| text(l).contains("expected =") || text(l).contains("actual ="))
            {
                continue;
            }
            let args = call.args();
            let constant = |e: tx0_syntax::SyntaxNode<'_>| {
                is_literal(e, &[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, TRUE_KW, FALSE_KW, NULL_KW])
                    || string_value(e).is_some()
            };
            // A message first, as in JUnit 4, moves the values one place on.
            let offset = usize::from(
                args.len() == 3 && string_value(args[0]).is_some() && call.name() != Some("assertSame"),
            );
            let (Some(expected), Some(actual)) = (args.get(offset), args.get(offset + 1)) else { continue };
            if constant(*expected) || !constant(*actual) {
                continue;
            }
            cx.report(*actual, "the literal expected value is passed as the actual one")
                .note("pass the expected value first")
                .emit();
        }
    }
}

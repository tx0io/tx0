use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};
use crate::types::{STRING, Type, type_of, unbox};

/// `assertEquals("42", count)` fails whatever `count` holds: a `String` never equals an
/// `Integer`, and the assertion compares them as objects. One side needs converting, or the
/// expected value was written with the wrong type.
///
/// Reported is `assertEquals`, `assertNotEquals` or `AssertJ`'s `isEqualTo` and `isNotEqualTo`
/// that compare a value whose type this file shows to be `String` with one of a numeric,
/// `char` or `boolean` type or box.
pub(crate) struct AssertionTypeMismatch(RuleInfo);

impl AssertionTypeMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-type-mismatch",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an assertion compares a string with a number or truth value, which are never equal",
        ))
    }
}

impl Default for AssertionTypeMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionTypeMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&[
            "assertEquals",
            "assertNotEquals",
            "isEqualTo",
            "isNotEqualTo",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let mismatch = |a: SyntaxNode<'_>, b: SyntaxNode<'_>| {
            let (Some(x), Some(y)) = (type_of(&scopes, a), type_of(&scopes, b)) else { return false };
            let other = |t: Type| {
                let t = unbox(t);
                t.is_numeric() || t == Type::Boolean
            };
            (x == STRING && other(y)) || (y == STRING && other(x))
        };
        for (node, call) in calls_named(cx, &["assertEquals", "assertNotEquals"]) {
            let args: Vec<_> = call.arguments().collect();
            let pair = match args.len() {
                3 if type_of(&scopes, args[0]) == Some(STRING)
                    && type_of(&scopes, args[1]) == Some(STRING) =>
                {
                    continue;
                }
                3 if type_of(&scopes, args[0]) == Some(STRING) => (args[1], args[2]),
                2 | 3 => (args[0], args[1]),
                _ => continue,
            };
            if mismatch(pair.0, pair.1) {
                found.push((node, "a `String` and a number or truth value are never equal"));
            }
        }
        for (node, call) in calls_named(cx, &["isEqualTo", "isNotEqualTo"]) {
            let Some(arg) = call.arguments().next().filter(|_| call.arg_count() == 1) else { continue };
            let Some(subject) = call.receiver.and_then(|r| Call::of(unparen(r))) else { continue };
            if subject.named("assertThat")
                && subject.arg_count() == 1
                && subject.arguments().next().is_some_and(|s| mismatch(s, arg))
            {
                found.push((node, "a `String` and a number or truth value are never equal"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

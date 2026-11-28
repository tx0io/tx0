use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, METHOD_CALL};
use tx0_syntax::SyntaxNode;

use super::support::calls_named;
use super::test_code::imports_from;
use crate::syntax::{Call, unparen};

/// `JUnit`'s `assertEquals(expected, actual)` and `AssertJ`'s `assertThat(actual).isEqualTo(expected)`
/// print a failure as "expected X but was Y". With the arguments swapped, the message
/// points the reader at the wrong value.
///
/// Reported, in files that use `JUnit` and not `TestNG`, is `assertEquals`, `assertNotEquals`,
/// `assertSame` or `assertArrayEquals` whose second argument, after an optional message,
/// is a literal or an upper-case constant while the first is not; and `assertThat` of a
/// literal followed by `isEqualTo`.
pub(crate) struct SwappedExpectedActual(RuleInfo);

impl SwappedExpectedActual {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-expected-actual",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an equality assertion gets the expected value where the actual one belongs, so a failure message says the two the wrong way round",
        ))
    }
}

impl Default for SwappedExpectedActual {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedExpectedActual {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "org.junit") && !imports_from(cx, "org.assertj")
            || imports_from(cx, "org.testng")
        {
            return;
        }
        let junit = imports_from(cx, "org.junit");
        let mut found = Vec::new();
        for (node, call) in
            calls_named(cx, &["assertEquals", "assertNotEquals", "assertSame", "assertArrayEquals"])
        {
            if !junit {
                break;
            }
            let args: Vec<_> = call.arguments().map(unparen).collect();
            let (expected, actual) = match args.as_slice() {
                [a, b] => (*a, *b),
                [m, a, b]
                    if super::support::is_string_literal(*m) && !super::support::is_string_literal(*b) =>
                {
                    (*a, *b)
                }
                _ => continue,
            };
            if constant(actual) && !constant(expected) {
                found.push(node);
            }
        }
        for (node, call) in calls_named(cx, &["isEqualTo"]) {
            let Some(inner) =
                call.receiver.map(unparen).filter(|r| r.kind() == METHOD_CALL).and_then(Call::of)
            else {
                continue;
            };
            if inner.named("assertThat")
                && inner.arg_count() == 1
                && inner.arguments().next().is_some_and(|a| constant(unparen(a)))
                && !call.arguments().next().is_some_and(|a| constant(unparen(a)))
            {
                found.push(node);
            }
        }
        found.sort_by_key(|n| n.id());
        for node in found {
            cx.report(node, "the expected value stands where the actual one belongs").emit();
        }
    }
}

/// Whether an expression is a literal other than `null` or a name in upper case.
fn constant(expr: SyntaxNode<'_>) -> bool {
    if expr.kind() == LITERAL {
        return expr.first_token().is_none_or(|t| t.kind() != tx0_java::kind::NULL_KW);
    }
    let token = match expr.kind() {
        k if k == tx0_java::kind::NAME_REF => expr.first_token(),
        k if k == tx0_java::kind::FIELD_ACCESS => expr.last_token(),
        _ => None,
    };
    token.is_some_and(|t| {
        t.text().len() > 1
            && t.text().iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
    })
}

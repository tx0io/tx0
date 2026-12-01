use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_CALL, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::imports;
use crate::scope::Scopes;
use crate::syntax::unparen;
use crate::types::{STRING, Type, type_of};

/// `assertEquals(0.5, ratio)` in a `JUnit` 4 test calls `Assert.assertEquals(double,
/// double)`, which `JUnit` 4 deprecates and implements as a failure: it always fails with
/// "Use assertEquals(expected, actual, delta) to compare floating-point numbers", whatever
/// the values. The same holds with a message first, and for `float` and `int` arguments
/// when one of them is floating-point, which Java widens to the same method. The test
/// fails for a reason that has nothing to do with the code under test.
///
/// Reported is `assertEquals` of `org.junit.Assert`, called on the class or imported
/// statically, with two arguments of primitive numeric types, or a `String` and two such,
/// of which one is `double` or `float`.
pub(crate) struct FloatAssertionWithoutDelta(RuleInfo);

impl FloatAssertionWithoutDelta {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-assertion-without-delta",
            Tier::Strict,
            Level::Error,
            &["bug", "test"],
            "a JUnit 4 `assertEquals` of floating-point numbers has no delta, so it always fails",
        ))
    }
}

impl Default for FloatAssertionWithoutDelta {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatAssertionWithoutDelta {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&["assertEquals"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let all = imports(cx);
        let class_imported = all.iter().any(|i| !i.is_static && i.path == "org.junit.Assert")
            || all.iter().any(|i| !i.is_static && i.on_demand && i.path == "org.junit");
        let static_imported = all.iter().any(|i| {
            i.is_static
                && (i.path == "org.junit.Assert.assertEquals" || i.on_demand && i.path == "org.junit.Assert")
        });
        if !class_imported && !static_imported {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in super::support::calls_named(cx, &["assertEquals"]) {
            let junit4 = match call.receiver.map(unparen) {
                None => static_imported,
                Some(r) => {
                    (r.kind() == NAME_REF && r.text() == b"Assert" && class_imported)
                        || r.text() == b"org.junit.Assert"
                }
            };
            if !junit4 {
                continue;
            }
            let args: Vec<_> = call.arguments().collect();
            let numbers = match args.as_slice() {
                [a, b] => [*a, *b],
                [m, a, b] if type_of(&scopes, *m) == Some(STRING) => [*a, *b],
                _ => continue,
            };
            let types: Vec<Option<Type>> = numbers.iter().map(|n| type_of(&scopes, *n)).collect();
            let primitive = types.iter().all(|t| t.is_some_and(Type::is_numeric));
            let floating = types.iter().any(|t| matches!(t, Some(Type::Double | Type::Float)));
            if primitive && floating {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this `assertEquals` of floating-point numbers always fails in JUnit 4")
                .note("pass a delta as the last argument: `assertEquals(expected, actual, 1e-9)`")
                .emit();
        }
    }
}

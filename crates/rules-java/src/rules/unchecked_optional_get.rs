use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, calls_named, enclosing, same_tokens, unparen};
use crate::types::is_class;

/// `result.get()` on an `Optional` throws `NoSuchElementException` when it is empty, which
/// is what an `Optional` is for: a value that may be missing. Without a check, the code
/// assumes it is always there. `orElse`, `orElseThrow` with a message, `ifPresent` or
/// `map` handle the missing case.
///
/// Reported are `get()` calls on variables declared as `Optional` in a method or lambda
/// that never calls `isPresent` or `isEmpty` on the same variable, and never asserts that
/// it holds a value, as `assertThat(result).isPresent()` does in `AssertJ` and `Truth`.
pub(crate) struct UncheckedOptionalGet(RuleInfo);

impl UncheckedOptionalGet {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-optional-get",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the value of an `Optional` is taken with `get()` without checking that it is there",
        ))
    }
}

impl Default for UncheckedOptionalGet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncheckedOptionalGet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["get"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["get"]) {
            let Some(receiver) = call.receiver.filter(|_| call.arg_count() == 0) else { continue };
            if !is_class(&scopes, receiver, "java.util.Optional") {
                continue;
            }
            let Some(body) = enclosing(expr).last() else { continue };
            let same = |r: SyntaxNode<'_>| same_tokens(unparen(r), unparen(receiver));
            let checked = body.descendants().filter_map(Call::of).any(|c| {
                if (c.named("isPresent") || c.named("isEmpty")) && c.receiver.is_some_and(same) {
                    return true;
                }
                // `assertThat(result).isPresent()` and the like.
                let asserted =
                    ["isPresent", "isNotEmpty", "hasValue", "contains", "hasValueSatisfying", "get"]
                        .iter()
                        .any(|n| c.named(n));
                asserted
                    && c.receiver.map(unparen).and_then(Call::of).is_some_and(|a| {
                        a.named("assertThat") && a.arg_count() == 1 && a.arguments().next().is_some_and(same)
                    })
            });
            if checked {
                continue;
            }
            let text = cx.one_line(receiver);
            cx.report(expr, format!("`{text}.get()` throws when the `Optional` is empty"))
                .note("handle the missing value with `orElse`, `orElseThrow` or `ifPresent`")
                .emit();
        }
    }
}

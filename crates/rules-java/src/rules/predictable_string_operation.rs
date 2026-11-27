use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{calls_named, string_value};
use crate::scope::Scopes;
use crate::syntax::{may_vary, same_tokens};
use crate::types::{STRING, type_of};

/// `text.substring(0)` returns the string unchanged, `text.replace("a", "a")` replaces
/// nothing, and `text.substring(i, i)` is always empty. Each was meant to do something
/// else, or does nothing.
///
/// Reported is `substring(0)` and `substring(x, x)` with the same simple expression, and
/// `replace`, `replaceAll` or `replaceFirst` with two equal string literals, on a receiver
/// of type `String`.
pub(crate) struct PredictableStringOperation(RuleInfo);

impl PredictableStringOperation {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-string-operation",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a string operation is called with arguments that make its result known in advance, such as `substring(0)` or `replace` of a text with itself",
        ))
    }
}

impl Default for PredictableStringOperation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PredictableStringOperation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["substring", "replace", "replaceAll", "replaceFirst"]) {
            if !call.receiver.is_some_and(|r| type_of(&scopes, r) == Some(STRING)) {
                continue;
            }
            let args: Vec<_> = call.arguments().collect();
            let known = if call.named("substring") {
                match args.as_slice() {
                    [start] => super::facts::int_value(*start) == Some(0),
                    [a, b] => same_tokens(*a, *b) && !may_vary(*a),
                    _ => false,
                }
            } else {
                match args.as_slice() {
                    [a, b] => string_value(*a).is_some_and(|x| Some(x) == string_value(*b)),
                    _ => false,
                }
            };
            if known {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the result of this string operation is known in advance").emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{ARG_LIST, BINARY_EXPR};
use tx0_rule::replace;

use super::support::calls_named;
use crate::scope::Scopes;
use crate::syntax::{Call, operation};
use crate::types::{STRING, Type, type_of};

/// In `"id: " + String.valueOf(id)` and `builder.append(String.valueOf(id))`, the
/// conversion happens either way; the call only adds noise.
///
/// Reported is `String.valueOf` of one argument whose type the file shows and that is not
/// an array, used as an operand of a string concatenation or as the argument of `append`.
/// The fix removes the call.
pub(crate) struct ValueOfInConcatenation(RuleInfo);

impl ValueOfInConcatenation {
    pub(crate) fn new() -> Self {
        Self(info(
            "value-of-in-concatenation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`String.valueOf` converts a value that string concatenation or `append` would convert anyway",
        ))
    }
}

impl Default for ValueOfInConcatenation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ValueOfInConcatenation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["valueOf"]) {
            if call.arg_count() != 1 || call.receiver.is_none_or(|r| r.text() != b"String") {
                continue;
            }
            let Some(arg) = call.arguments().next() else { continue };
            let Some(ty) = type_of(&scopes, arg) else { continue };
            if matches!(ty, Type::Array | Type::Null | Type::Char) {
                continue;
            }
            let Some(parent) = node.parent() else { continue };
            let concatenated = parent.kind() == BINARY_EXPR
                && operation(parent).is_some_and(|op| {
                    let other = if op.left == node { op.right } else { op.left };
                    op.operator == "+" && type_of(&scopes, other) == Some(STRING)
                });
            let appended = parent.kind() == ARG_LIST
                && parent.children().count() == 1
                && parent.parent().and_then(Call::of).is_some_and(|c| c.named("append"));
            if concatenated || appended {
                found.push((node, arg, appended));
            }
        }
        for (node, arg, appended) in found {
            let text = cx.text_of(arg).to_owned();
            let text = if arg.kind() == BINARY_EXPR || arg.kind() == tx0_java::kind::CONDITIONAL_EXPR {
                format!("({text})")
            } else {
                text
            };
            cx.report(node, "the value is converted to a string here anyway")
                // `append(v)` may pick another overload than `append(String)`, even the method
                // that makes the call; in a concatenation the conversion is the same.
                .fix(
                    if appended { Applicability::Unsafe } else { Applicability::Safe },
                    "remove String.valueOf",
                    vec![replace(node, text)],
                )
                .emit();
        }
    }
}

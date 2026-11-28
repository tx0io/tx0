use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{LITERAL, NULL_KW};

use super::support::calls_named;
use super::test_code::imports_from;
use crate::syntax::unparen;

/// A receiver registered without a broadcast permission accepts intents from every app on
/// the device, which can then trigger whatever it does. The four-argument form takes the
/// permission a sender needs.
///
/// Reported, in files that import `android`, is `registerReceiver` with two arguments, or
/// with three where the third is not a string, or with `null` as the permission.
pub(crate) struct ReceiverWithoutPermission(RuleInfo);

impl ReceiverWithoutPermission {
    pub(crate) fn new() -> Self {
        Self(info(
            "receiver-without-permission",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-925"],
            "registerReceiver names no sender permission, so intents from every app on the device reach the receiver",
        ))
    }
}

impl Default for ReceiverWithoutPermission {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReceiverWithoutPermission {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "android.") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["registerReceiver"]) {
            let args: Vec<_> = call.arguments().map(unparen).collect();
            let null = |n: &tx0_syntax::SyntaxNode<'_>| {
                n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == NULL_KW)
            };
            let open = match args.as_slice() {
                [_, _] => true,
                [_, _, third] => {
                    !super::support::is_string_literal(*third) && third.kind() != tx0_java::kind::FIELD_ACCESS
                        || null(third)
                }
                [_, _, permission, _] | [_, _, permission, _, _] => null(permission),
                _ => false,
            };
            if open {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "any app can send intents to this receiver").emit();
        }
    }
}

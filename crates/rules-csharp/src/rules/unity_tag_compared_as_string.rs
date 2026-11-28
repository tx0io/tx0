use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{is_string_literal, operation, unparen, uses_namespace};

use super::info;

/// Reading `gameObject.tag` copies the tag into a new string each time; `CompareTag("Player")`
/// compares without allocating and reports unknown tags.
pub(crate) struct UnityTagComparedAsString(RuleInfo);

impl UnityTagComparedAsString {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-tag-compared-as-string",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a Unity tag is compared as a string, which allocates, where `CompareTag` does not",
        ))
    }
}

impl Default for UnityTagComparedAsString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityTagComparedAsString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["UnityEngine"]) {
            return;
        }
        if !uses_namespace(cx, "UnityEngine") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (left, right) = (unparen(op.left), unparen(op.right));
            let tag = |n: tx0_syntax::SyntaxNode<'_>| n.text() == b"tag" || n.text().ends_with(b".tag");
            if (tag(left) && is_string_literal(right)) || (tag(right) && is_string_literal(left)) {
                cx.report(expr, "the tag is compared as a string").note("use `CompareTag`").emit();
            }
        }
    }
}

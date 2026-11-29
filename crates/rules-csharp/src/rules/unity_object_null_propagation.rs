use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, CONDITIONAL_ACCESS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, operation, unparen, uses_namespace};
use crate::types::type_of;

use super::info;

/// Unity objects that were destroyed compare equal to `null` through an overloaded `==`, but
/// `?.` and `??` test the reference directly and see the destroyed object as alive; the next
/// access then throws. An explicit `== null` test, or an implicit bool test, uses Unity's
/// check. The rule reports `?.` and `??` on `GetComponent` results and on variables declared
/// with common Unity object types, in files that use `UnityEngine`.
pub(crate) struct UnityObjectNullPropagation(RuleInfo);

impl UnityObjectNullPropagation {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-object-null-propagation",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`?.` or `??` is used on a Unity object, which skips Unity's own check for destroyed objects",
        ))
    }
}

impl Default for UnityObjectNullPropagation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityObjectNullPropagation {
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
        for access in cx.nodes_of(CONDITIONAL_ACCESS) {
            if let Some(receiver) = access.first_child()
                && unity_object(receiver)
            {
                cx.report(access, "`?.` skips Unity's check for destroyed objects").emit();
            }
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator == "??" && unity_object(op.left) {
                cx.report(expr, "`??` skips Unity's check for destroyed objects").emit();
            }
        }
    }
}

const UNITY_TYPES: [&str; 14] = [
    "GameObject",
    "Transform",
    "Rigidbody",
    "Rigidbody2D",
    "Collider",
    "Collider2D",
    "Camera",
    "Renderer",
    "Animator",
    "AudioSource",
    "Material",
    "Texture2D",
    "Sprite",
    "MonoBehaviour",
];

fn unity_object(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if Call::of(expr).is_some_and(|c| c.name.text().starts_with(b"GetComponent")) {
        return true;
    }
    type_of(expr).is_some_and(|t| UNITY_TYPES.contains(&t.as_str()))
}

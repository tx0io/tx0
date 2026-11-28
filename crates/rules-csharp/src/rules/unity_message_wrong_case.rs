use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BASE_LIST, CLASS_DECL, METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::{members, name_text, uses_namespace};

use super::info;

/// Unity finds its messages by exact name: `update`, `Fixedupdate` or `OnTriggerenter` are
/// ordinary methods that never run. The rule reports methods of classes deriving from
/// `MonoBehaviour` whose names match a known message when case is ignored, but not exactly.
pub(crate) struct UnityMessageWrongCase(RuleInfo);

impl UnityMessageWrongCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-message-wrong-case",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method of a Unity script is named like a Unity message but with different letter case, so Unity never calls it",
        ))
    }
}

impl Default for UnityMessageWrongCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityMessageWrongCase {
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
        for class in cx.nodes_of(CLASS_DECL) {
            if !class.child(BASE_LIST).is_some_and(|b| b.text().windows(9).any(|w| w == b"Behaviour")) {
                continue;
            }
            for method in members(class).filter(|m| m.kind() == METHOD_DECL) {
                let name = name_text(method);
                let Some(message) = MESSAGES.iter().find(|m| m.eq_ignore_ascii_case(&name)) else { continue };
                if *message != name {
                    cx.report(
                        method.child(NAME).unwrap_or(method),
                        format!("`{name}` is not the Unity message `{message}`, so Unity never calls it"),
                    )
                    .emit();
                }
            }
        }
    }
}

const MESSAGES: [&str; 24] = [
    "Awake",
    "Start",
    "Update",
    "FixedUpdate",
    "LateUpdate",
    "OnEnable",
    "OnDisable",
    "OnDestroy",
    "OnGUI",
    "OnTriggerEnter",
    "OnTriggerExit",
    "OnTriggerStay",
    "OnCollisionEnter",
    "OnCollisionExit",
    "OnCollisionStay",
    "OnTriggerEnter2D",
    "OnTriggerExit2D",
    "OnCollisionEnter2D",
    "OnCollisionExit2D",
    "OnMouseDown",
    "OnMouseUp",
    "OnApplicationQuit",
    "OnApplicationPause",
    "OnValidate",
];

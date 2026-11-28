use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BASE_LIST, CLASS_DECL, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::syntax::{name_text, uses_namespace};
use crate::types::{type_child, type_text};

use super::info;

/// Components exist only attached to a game object, and scriptable objects only through the
/// engine. `new` gives an object that Unity does not know: its messages never run and its
/// Unity properties throw. `AddComponent<T>()` and `ScriptableObject.CreateInstance<T>()`
/// create them properly. The rule reports `new` of classes in the same file that derive
/// from `MonoBehaviour` or `ScriptableObject` directly.
pub(crate) struct UnityObjectCreatedWithNew(RuleInfo);

impl UnityObjectCreatedWithNew {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-object-created-with-new",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `MonoBehaviour` or `ScriptableObject` declared in the file is created with `new`, which Unity does not support",
        ))
    }
}

impl Default for UnityObjectCreatedWithNew {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityObjectCreatedWithNew {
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
        let unity_classes: Vec<String> = cx
            .nodes_of(CLASS_DECL)
            .filter(|c| {
                c.child(BASE_LIST).is_some_and(|b| {
                    b.text().windows(13).any(|w| w == b"MonoBehaviour" || w == b"ScriptableObj")
                })
            })
            .map(name_text)
            .collect();
        if unity_classes.is_empty() {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            let Some(ty) = type_child(new).map(type_text) else { continue };
            if unity_classes.contains(&ty) {
                cx.report(new, format!("`{ty}` is a Unity object and cannot be created with `new`"))
                    .note("use `AddComponent` or `ScriptableObject.CreateInstance`")
                    .emit();
            }
        }
    }
}

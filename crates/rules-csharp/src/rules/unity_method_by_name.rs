use crate::syntax::{calls_named, is_string_literal, unparen, uses_namespace};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Invoke("Spawn", 1f)`, `InvokeRepeating`, `SendMessage` and `StartCoroutine("Name")` find
/// the method by a string at run time: a renamed method breaks silently, and the lookup is
/// slow. A coroutine or a direct call names the method in code.
pub(crate) struct UnityMethodByName(RuleInfo);

impl UnityMethodByName {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-method-by-name",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a Unity method is invoked by its name in a string, which the compiler cannot check",
        ))
    }
}

impl Default for UnityMethodByName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityMethodByName {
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
        for call in calls_named(
            cx,
            &[
                "Invoke",
                "InvokeRepeating",
                "SendMessage",
                "SendMessageUpwards",
                "BroadcastMessage",
                "StartCoroutine",
                "StopCoroutine",
            ],
        ) {
            if call.arguments().next().is_some_and(|a| is_string_literal(unparen(a))) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{name}` finds its method by a string")).emit();
            }
        }
    }
}

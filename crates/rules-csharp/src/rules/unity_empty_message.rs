use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::{name, uses_namespace};

use super::info;

/// Unity calls `Update`, `FixedUpdate`, `LateUpdate`, `OnGUI`, `Start` and `Awake` on every
/// script that declares them, whatever they contain; an empty one costs a native-to-managed
/// call per object and frame. Templates leave them behind; removing them is free.
pub(crate) struct UnityEmptyMessage(RuleInfo);

impl UnityEmptyMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "unity-empty-message",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a Unity message such as `Update` or `Start` is declared with an empty body, which Unity still calls",
        ))
    }
}

impl Default for UnityEmptyMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnityEmptyMessage {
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
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(n) = name(method) else { continue };
            if !matches!(n, b"Update" | b"FixedUpdate" | b"LateUpdate" | b"OnGUI" | b"Start" | b"Awake") {
                continue;
            }
            let empty = method.child(BLOCK).is_some_and(|b| {
                b.children().next().is_none()
                    && !b.tokens().skip(1).any(|t| {
                        t.leading_trivia().any(|p| p.text().starts_with(b"//") || p.text().starts_with(b"/*"))
                    })
            });
            if empty {
                let shown = String::from_utf8_lossy(n).into_owned();
                cx.report(
                    method.child(NAME).unwrap_or(method),
                    format!("the empty `{shown}` is still called by Unity"),
                )
                .emit();
            }
        }
    }
}

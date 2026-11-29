use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ABSTRACT_KW, CLASS_DECL, EXPLICIT_INTERFACE, EXTERN_KW, INTERNAL_KW, METHOD_DECL, NAME, OVERRIDE_KW,
    PROTECTED_KW, PUBLIC_KW, STRUCT_DECL, VIRTUAL_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, has_modifier, has_word_modifier, ident_count, members, uses_namespace};

use super::info;

/// A private method that nothing in its file calls is dead code: only its own type could call
/// it. The rule counts uses by name in the whole file, so overloads keep each other alive.
/// Partial types, methods with attributes, Unity message methods, methods named in strings
/// such as a `[DebuggerDisplay]` text, and files that look up members by name through
/// reflection are left alone.
pub(crate) struct UnusedPrivateMethod(RuleInfo);

impl UnusedPrivateMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-private-method",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a private method is never called",
        ))
    }
}

impl Default for UnusedPrivateMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedPrivateMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if cx.text_has("GetMethod") || cx.text_has("BindingFlags") || uses_namespace(cx, "UnityEngine") {
            return;
        }
        for kind in [CLASS_DECL, STRUCT_DECL] {
            for ty in cx.nodes_of(kind) {
                if has_word_modifier(ty, "partial") {
                    continue;
                }
                for method in members(ty).filter(|m| m.kind() == METHOD_DECL) {
                    let skip = [
                        PUBLIC_KW,
                        PROTECTED_KW,
                        INTERNAL_KW,
                        OVERRIDE_KW,
                        VIRTUAL_KW,
                        ABSTRACT_KW,
                        EXTERN_KW,
                    ]
                    .iter()
                    .any(|k| has_modifier(method, *k))
                        || method.child(EXPLICIT_INTERFACE).is_some()
                        || !attributes(method).is_empty()
                        || has_word_modifier(method, "partial");
                    if skip {
                        continue;
                    }
                    let Some(name) = method.child(NAME) else { continue };
                    if name.text() == b"Main" {
                        continue;
                    }
                    // The search of the text only for the few names used once at most.
                    let called_in_text =
                        || text.matches(&format!("{}(", String::from_utf8_lossy(name.text()))).count() > 1;
                    if ident_count(cx, name.text()) <= 1 && !called_in_text() {
                        let shown = String::from_utf8_lossy(name.text()).into_owned();
                        cx.report(name, format!("the private method `{shown}` is never called")).emit();
                    }
                }
            }
        }
    }
}

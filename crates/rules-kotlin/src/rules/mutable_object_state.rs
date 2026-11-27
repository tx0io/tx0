use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A public `var` in an object, a companion object or at the top level is one value shared by
/// the whole program that any code can set, which makes behavior depend on the order of
/// unrelated code and makes tests interfere with each other. Private state behind functions, or
/// values passed in, keep changes in view.
pub(crate) struct MutableObjectState(RuleInfo);

impl MutableObjectState {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-global-state",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an object or the top level holds a public `var`, state that any code can change",
        ))
    }
}

impl Default for MutableObjectState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableObjectState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if decl.child_token(VAR_KW).is_none()
                || [PRIVATE_KW, INTERNAL_KW, PROTECTED_KW].iter().any(|k| has_modifier(decl, *k))
            {
                continue;
            }
            let Some(parent) = decl.parent() else { continue };
            let global = match parent.kind() {
                SOURCE_FILE => !std::path::Path::new(cx.path())
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("kts")),
                CLASS_BODY => parent.parent().is_some_and(|p| p.kind() == OBJECT_DECL),
                _ => false,
            };
            if !global || has_modifier(decl, LATEINIT_KW) && !annotations(decl).is_empty() {
                continue;
            }
            if decl.children().any(|c| {
                c.kind() == PROPERTY_ACCESSOR
                    && c.child_token(SET_KW).is_some()
                    && c.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == PRIVATE_KW))
            }) {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, format!("`{}` is global state that any code can change", text(at))).emit();
        }
    }
}

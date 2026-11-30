use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INTERFACE_DECL, METHOD_DECL, NAME, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{enclosing_type, has_attribute, has_modifier, name_text};

/// Blazor calls a `[JSInvokable]` method from JavaScript by reflection over public methods
/// only: on a private, protected or internal method the call from script fails at run time
/// with an error that names no such method. Methods marked `[JSInvokable]` must be public.
pub(crate) struct JsInvokableNotPublic(RuleInfo);

impl JsInvokableNotPublic {
    pub(crate) fn new() -> Self {
        Self(info(
            "js-invokable-not-public",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a method that script code is to invoke is not public, so the call from script fails at run time",
        ))
    }
}

impl Default for JsInvokableNotPublic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JsInvokableNotPublic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            if !has_attribute(decl, "JSInvokable") || has_modifier(decl, PUBLIC_KW) {
                continue;
            }
            // Members of an interface are public without saying so.
            if enclosing_type(decl).is_some_and(|t| t.kind() == INTERFACE_DECL) {
                continue;
            }
            cx.report(
                decl.child(NAME).unwrap_or(decl),
                format!("`[JSInvokable]` method `{}` is not public", name_text(decl)),
            )
            .note("script code can invoke only public methods; make it public")
            .emit();
        }
    }
}

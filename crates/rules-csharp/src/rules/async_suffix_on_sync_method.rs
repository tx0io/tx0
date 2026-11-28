use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, OVERRIDE_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// The suffix `Async` tells callers that a method returns something to await. A method that
/// returns `void` or a plain value under that name invites `await` on something that cannot be
/// awaited, or hides that a call blocks. The rule reports methods named `...Async` whose
/// declared return type is `void` or a built-in type, except overrides. The older
/// event-based pattern of .NET names `void` methods `...Async` and reports completion with an
/// event, so the rule is in the `all` tier.
pub(crate) struct AsyncSuffixOnSyncMethod(RuleInfo);

impl AsyncSuffixOnSyncMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-suffix-on-sync-method",
            Tier::All,
            Level::Warning,
            &["smell"],
            "a method is named with the suffix `Async` but returns neither a task nor an async stream",
        ))
    }
}

impl Default for AsyncSuffixOnSyncMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncSuffixOnSyncMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            let name = name_text(decl);
            if !name.ends_with("Async") || name == "Async" || has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(ty) = type_child(decl).map(type_text) else { continue };
            if matches!(
                ty.as_str(),
                "void" | "bool" | "int" | "long" | "string" | "object" | "double" | "byte[]"
            ) {
                cx.report(decl.child(NAME).unwrap_or(decl), format!("`{name}` returns `{ty}`, not a task"))
                    .emit();
            }
        }
    }
}

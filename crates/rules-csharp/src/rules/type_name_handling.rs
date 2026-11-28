use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{IDENT, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::one_line;

/// With `TypeNameHandling` other than `None`, Json.NET creates the types named in `$type`
/// properties of the input. Untrusted JSON can then make it construct dangerous types. Leave
/// it at `None`, or restrict the types with a serialization binder.
pub(crate) struct TypeNameHandling(RuleInfo);

impl TypeNameHandling {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-name-handling",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "Json.NET is set to read type names from the JSON, which lets the input choose types",
        ))
    }
}

impl Default for TypeNameHandling {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeNameHandling {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for access in cx.nodes_of(MEMBER_ACCESS) {
            let last = access.child_tokens().filter(|t| t.kind() == IDENT).last();
            let Some(receiver) = access.first_child() else { continue };
            if !receiver.text().ends_with(b"TypeNameHandling") || last.is_none_or(|t| t.text() == b"None") {
                continue;
            }
            if access.parent().is_some_and(|p| p.kind() == MEMBER_ACCESS) {
                continue;
            }
            let shown = one_line(cx, access);
            cx.report(access, format!("`{shown}` lets the JSON choose the types that are created")).emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BASE_LIST, INTERFACE_DECL, NAME, TYPE_BODY};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::name_text;

/// An empty interface is used as a marker on types, which attributes do more clearly; or it
/// was never finished. Interfaces that extend others and gather them under one name are left
/// alone.
pub(crate) struct EmptyInterface(RuleInfo);

impl EmptyInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-interface",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an interface declares no members",
        ))
    }
}

impl Default for EmptyInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(INTERFACE_DECL) {
            if decl.child(BASE_LIST).is_some() {
                continue;
            }
            if decl.child(TYPE_BODY).is_some_and(|b| b.children().next().is_none()) {
                let name = name_text(decl);
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("the interface `{name}` declares no members"),
                )
                .emit();
            }
        }
    }
}

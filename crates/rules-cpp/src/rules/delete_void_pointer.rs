use tx0_cpp::kind::DELETE_EXPR;

use crate::facts::name_of;
use crate::scope::Scopes;
use crate::syntax::unparen;
use crate::types::{Base, decl_type};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `delete` needs the object's type to call its destructor and find the size; through a `void *`
/// neither is known. The pointer is converted back to its real type before `delete`.
pub(crate) struct DeleteVoidPointer(RuleInfo);

impl DeleteVoidPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "delete-void-pointer",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `void *` is deleted, which is undefined behaviour and runs no destructor",
        ))
    }
}

impl Default for DeleteVoidPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteVoidPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("delete") {
            return;
        }
        let scopes = Scopes::of(cx);
        for delete in cx.nodes_of(DELETE_EXPR) {
            let Some(operand) = delete.children().last().map(unparen) else { continue };
            let Some(decl) = scopes.decl_of(operand) else { continue };
            let void_pointer = decl_type(&scopes, &decl)
                .is_some_and(|t| t.derived.len() == 1 && t.is_pointer() && t.base == Base::Void);
            if !void_pointer {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(delete, format!("`{name}` is a `void *`, which `delete` cannot destroy"))
                .note("cast the pointer back to the type of the object before deleting it")
                .emit();
        }
    }
}

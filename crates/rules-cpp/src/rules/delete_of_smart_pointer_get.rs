use tx0_cpp::kind::DELETE_EXPR;

use crate::cxx::{MemberCall, std_type, text};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A `std::unique_ptr` or `std::shared_ptr` still owns the object after `get()`; deleting
/// the raw pointer frees it while the owner keeps it, and the owner's destructor frees it a
/// second time.
pub(crate) struct DeleteOfSmartPointerGet(RuleInfo);

impl DeleteOfSmartPointerGet {
    pub(crate) fn new() -> Self {
        Self(info(
            "delete-of-smart-pointer-get",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-415"],
            "the pointer from `get()` of a smart pointer is deleted, and the smart pointer deletes it again",
        ))
    }
}

impl Default for DeleteOfSmartPointerGet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteOfSmartPointerGet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("get()") {
            return;
        }
        let scopes = Scopes::of(cx);
        for delete in cx.nodes_of(DELETE_EXPR) {
            let Some(operand) = delete.children().last().map(unparen) else { continue };
            let Some(call) = MemberCall::of(operand).filter(|c| c.name == b"get") else { continue };
            let owner = scopes
                .decl_of(call.object)
                .is_some_and(|d| std_type(cx, d.specifiers, &["unique_ptr", "shared_ptr"]).is_some());
            if !owner {
                continue;
            }
            let object = text(cx, call.object);
            cx.report(delete, format!("the object of `{object}` is deleted while `{object}` still owns it"))
                .note("call `reset()` on the smart pointer instead")
                .emit();
        }
    }
}

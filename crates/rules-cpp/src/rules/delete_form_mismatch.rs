use tx0_cpp::kind::{ASSIGN_EXPR, DELETE_EXPR, EQ, INIT_DECLARATOR, NEW_EXPR};

use crate::cxx::{is_array_delete, is_array_new};
use crate::facts::{function_of, name_of};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// An array made with `new T[n]` must be freed with `delete[]`, and a single object made with
/// `new T` with `delete`; the other form is undefined behaviour and usually skips destructors or
/// corrupts the heap. The rule follows local variables whose every allocation in the function
/// has the same form.
pub(crate) struct DeleteFormMismatch(RuleInfo);

impl DeleteFormMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "delete-form-mismatch",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-762"],
            "memory from `new[]` is freed with `delete`, or memory from `new` with `delete[]`",
        ))
    }
}

impl Default for DeleteFormMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteFormMismatch {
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
            if decl.kind != DeclKind::Local || !decl.certain() {
                continue;
            }
            let Some(function) = function_of(delete) else { continue };
            let mut forms = Vec::new();
            if decl.node.kind() == INIT_DECLARATOR && decl.node.child_token(EQ).is_some() {
                let init = decl.node.children().last().map(unparen);
                forms.push(init.filter(|i| i.kind() == NEW_EXPR));
            }
            for assign in function.descendants().filter(|n| n.kind() == ASSIGN_EXPR) {
                let Some(op) = operation(assign) else { continue };
                if op.op() == EQ && scopes.decl_of(op.left) == Some(decl) {
                    let value = unparen(op.right);
                    forms.push(Some(value).filter(|v| v.kind() == NEW_EXPR));
                }
            }
            let Some(news) = forms.into_iter().collect::<Option<Vec<_>>>() else { continue };
            let Some(first) = news.first() else { continue };
            let array = is_array_new(*first);
            if news.iter().any(|n| is_array_new(*n) != array) || is_array_delete(delete) == array {
                continue;
            }
            let name = name_of(decl.name);
            let (made, freed) = if array { ("new[]", "delete") } else { ("new", "delete[]") };
            cx.report(delete, format!("`{name}` is made with `{made}` and freed with `{freed}`"))
                .label(*first, "allocated here")
                .note(if array { "free arrays with `delete[]`" } else { "free single objects with `delete`" })
                .emit();
        }
    }
}

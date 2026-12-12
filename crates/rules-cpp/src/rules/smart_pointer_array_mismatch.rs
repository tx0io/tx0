use tx0_cpp::kind::{ARG_LIST, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST, L_BRACK, NEW_EXPR};

use crate::cxx::{is_array_new, std_template};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::unique_ptr<int> p(new int[n]);` frees the array with `delete`, not `delete[]`, which is
/// undefined behaviour. The array form, `std::unique_ptr<int[]>`, frees with `delete[]`; a
/// `std::vector` is usually better still. A pointer given a deleter is left alone.
pub(crate) struct SmartPointerArrayMismatch(RuleInfo);

impl SmartPointerArrayMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "smart-pointer-array-mismatch",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-762"],
            "a `std::unique_ptr` or `std::shared_ptr` of a single object takes an array made with `new[]`, and frees it with `delete`",
        ))
    }
}

impl Default for SmartPointerArrayMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmartPointerArrayMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("_ptr") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(specifiers) = declaration.child(tx0_cpp::kind::SPECIFIERS) else { continue };
            let Some((name, args)) = std_template(cx, specifiers, &["unique_ptr", "shared_ptr"]) else {
                continue;
            };
            let element_array = args.children().next().is_some_and(|t| {
                t.descendants().any(|d| d.child_token(L_BRACK).is_some()) || t.child_token(L_BRACK).is_some()
            });
            if element_array {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let list = init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST);
                // A second argument is a deleter, which frees the array its own way.
                if list.is_some_and(|l| l.children().nth(1).is_some()) {
                    continue;
                }
                let value = list.and_then(|l| l.children().next()).map(unparen);
                let Some(new) = value.filter(|v| v.kind() == NEW_EXPR && is_array_new(*v)) else { continue };
                cx.report(new, format!("this array is owned by a `std::{name}` of a single object, which frees it with `delete`"))
                    .note(format!("declare the pointer as `std::{name}<T[]>`, or use `std::vector`"))
                    .emit();
            }
        }
    }
}

use tx0_cpp::kind::{AMP, ARG_LIST, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST, PREFIX_EXPR};

use crate::cxx::std_type;
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::unique_ptr<T> p(&local);` makes the smart pointer delete `local` when it goes away,
/// which frees stack memory: undefined behaviour, usually a crash.
pub(crate) struct SmartPointerToLocal(RuleInfo);

impl SmartPointerToLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "smart-pointer-to-local",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-590"],
            "a smart pointer takes the address of a local variable, and deletes memory that `new` did not allocate",
        ))
    }
}

impl Default for SmartPointerToLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmartPointerToLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("_ptr") {
            return;
        }
        let scopes = Scopes::of(cx);
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["unique_ptr", "shared_ptr"])
                .is_none()
            {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(args) =
                    init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)
                else {
                    continue;
                };
                let all: Vec<_> = args.children().collect();
                let [first] = all.as_slice() else { continue };
                let first = unparen(*first);
                if first.kind() != PREFIX_EXPR || first.child_token(AMP).is_none() {
                    continue;
                }
                let Some(decl) = first.first_child().and_then(|o| scopes.decl_of(o)) else { continue };
                if !matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) || !crate::cxx::by_value(&decl)
                {
                    continue;
                }
                let name = name_of(decl.name);
                cx.report(first, format!("the smart pointer will delete the local `{name}`"))
                    .note("allocate the object with `std::make_unique`, or use a plain pointer that does not own it")
                    .emit();
            }
        }
    }
}

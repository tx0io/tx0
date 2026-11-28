use tx0_cpp::kind::{ARG_LIST, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST};

use crate::cxx::{MemberCall, std_type, text};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::unique_ptr<T> b(a.get());` gives `b` the raw pointer that `a` still owns; both delete it.
/// Ownership moves with `std::move(a)`, and a `std::shared_ptr` is shared by copying it.
pub(crate) struct SmartPointerFromGet(RuleInfo);

impl SmartPointerFromGet {
    pub(crate) fn new() -> Self {
        Self(info(
            "smart-pointer-from-get",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-415"],
            "a smart pointer is initialized with `get()` of another smart pointer, so two owners delete the same object",
        ))
    }
}

impl Default for SmartPointerFromGet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmartPointerFromGet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("get()") {
            return;
        }
        let scopes = Scopes::of(cx);
        let owners = ["unique_ptr", "shared_ptr"];
        for declaration in cx.nodes_of(DECLARATION) {
            if std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &owners).is_none() {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(list) =
                    init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)
                else {
                    continue;
                };
                let all: Vec<_> = list.children().collect();
                let [only] = all.as_slice() else { continue };
                let Some(call) = MemberCall::of(unparen(*only)).filter(|c| c.name == b"get") else {
                    continue;
                };
                if scopes.decl_of(call.object).is_none_or(|d| std_type(cx, d.specifiers, &owners).is_none()) {
                    continue;
                }
                let object = text(cx, call.object);
                cx.report(*only, format!("the object of `{object}` gets a second owner"))
                    .note("move or copy the smart pointer itself instead of its raw pointer")
                    .emit();
            }
        }
    }
}

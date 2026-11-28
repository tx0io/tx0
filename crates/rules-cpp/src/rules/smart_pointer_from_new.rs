use tx0_cpp::kind::{ARG_LIST, DECLARATION, INIT_DECLARATOR, INITIALIZER_LIST, NEW_EXPR};

use crate::cxx::{is_array_new, std_type};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::make_unique<T>(args)` names the type once, cannot leak between the allocation and
/// the construction of the owner, and for `std::shared_ptr` allocates the object and its
/// count together. Arrays and owners with a custom deleter are left alone.
pub(crate) struct SmartPointerFromNew(RuleInfo);

impl SmartPointerFromNew {
    pub(crate) fn new() -> Self {
        Self(info(
            "smart-pointer-from-new",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a `std::unique_ptr` or `std::shared_ptr` is initialized with `new`, where `std::make_unique` or `std::make_shared` says it once",
        ))
    }
}

impl Default for SmartPointerFromNew {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmartPointerFromNew {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("new") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(kind) =
                std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["unique_ptr", "shared_ptr"])
            else {
                continue;
            };
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(args) =
                    init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)
                else {
                    continue;
                };
                let all: Vec<_> = args.children().collect();
                let [only] = all.as_slice() else { continue };
                let only = unparen(*only);
                let placement = only.child(ARG_LIST).is_some_and(|a| {
                    a.text_range().start
                        < only.child(tx0_cpp::kind::TYPE_NAME).map_or(0, |t| t.text_range().start)
                });
                if only.kind() != NEW_EXPR || is_array_new(only) || placement {
                    continue;
                }
                let maker = if kind == "unique_ptr" { "make_unique" } else { "make_shared" };
                cx.report(only, format!("the `std::{kind}` is initialized with `new`"))
                    .note(format!("use `std::{maker}<T>(...)`"))
                    .emit();
            }
        }
    }
}

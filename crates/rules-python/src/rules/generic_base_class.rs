use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, CLASS_DEF, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::last_name;

use super::info;

/// `class Box(Generic[T])` needs a module-level `T = TypeVar("T")`; `class Box[T]:` declares the
/// parameter where it is used and scopes it to the class. The older form remains for code
/// that supports earlier versions.
pub(crate) struct GenericBaseClass(RuleInfo);

impl GenericBaseClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "generic-base-class",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a class becomes generic by deriving from `Generic[T]`, where Python 3.12 declares type parameters in brackets after the name",
        ))
    }
}

impl Default for GenericBaseClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GenericBaseClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Generic[") {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(list) = class.child(ARG_LIST) else { continue };
            for base in list.children().filter(|b| b.kind() == SUBSCRIPT_EXPR) {
                if base.first_child().and_then(last_name) == Some(b"Generic") {
                    cx.report(base, "type parameters can be declared as `class Name[T]:`").emit();
                }
            }
        }
    }
}

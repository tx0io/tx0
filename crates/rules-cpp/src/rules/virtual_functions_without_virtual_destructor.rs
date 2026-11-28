use tx0_cpp::kind::{BASE_CLAUSE, CLASS_SPEC, DESTRUCTOR_NAME, MEMBER_LIST, NAME};

use crate::cxx::{Access, class_members, class_name, has_macro_members, is_final};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A class with virtual functions is meant to be used through pointers to it; `delete base` on
/// an object of a derived class with a non-virtual destructor is undefined behaviour and in
/// practice runs only the base destructor. The destructor is made virtual, or protected when
/// objects are never deleted through the base. Classes with base classes, which may have a
/// virtual destructor already, final classes and classes with macros among their members are
/// left alone.
pub(crate) struct VirtualFunctionsWithoutVirtualDestructor(RuleInfo);

impl VirtualFunctionsWithoutVirtualDestructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "virtual-functions-without-virtual-destructor",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class with virtual functions has a public destructor that is not virtual, so deleting through a base pointer skips the derived destructor",
        ))
    }
}

impl Default for VirtualFunctionsWithoutVirtualDestructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VirtualFunctionsWithoutVirtualDestructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("virtual") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            if class.child(MEMBER_LIST).is_none()
                || class.child(BASE_CLAUSE).is_some()
                || is_final(class)
                || has_macro_members(class)
            {
                continue;
            }
            let Some(name) = class_name(class) else { continue };
            let members = class_members(class);
            let destructor =
                |m: &&crate::cxx::Member<'_>| m.name().is_some_and(|n| n.kind() == DESTRUCTOR_NAME);
            let virtual_function =
                members.iter().any(|m| m.function.is_some() && m.is_virtual() && !destructor(&m));
            if !virtual_function {
                continue;
            }
            if members.iter().find(destructor).is_some_and(|d| d.is_virtual() || d.access != Access::Public) {
                continue;
            }
            let Some(at) = class.child(NAME) else { continue };
            let name = String::from_utf8_lossy(name);
            cx.report(
                at,
                format!("`{name}` has virtual functions and a public destructor that is not virtual"),
            )
            .note("declare `virtual ~Name() = default;`, or make the destructor protected")
            .emit();
        }
    }
}

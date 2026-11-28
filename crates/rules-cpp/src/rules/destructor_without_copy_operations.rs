use tx0_cpp::kind::{BASE_CLAUSE, CLASS_SPEC, COMPOUND_STMT, DESTRUCTOR_NAME, NAME, OPERATOR_NAME};

use crate::cxx::{class_members, class_name, has_macro_members, params, takes_own_class};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A class that needs a destructor usually owns a resource, and the copy operations the
/// compiler generates copy the handle, so two objects free it. Declaring the copy constructor
/// and copy assignment, as defined, defaulted or deleted, states what copying means. Classes
/// with base classes or macros among their members are left alone, since those may take care
/// of copying.
pub(crate) struct DestructorWithoutCopyOperations(RuleInfo);

impl DestructorWithoutCopyOperations {
    pub(crate) fn new() -> Self {
        Self(info(
            "destructor-without-copy-operations",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a class defines a destructor but neither declares nor deletes its copy constructor and copy assignment",
        ))
    }
}

impl Default for DestructorWithoutCopyOperations {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DestructorWithoutCopyOperations {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('~') {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            if class.child(BASE_CLAUSE).is_some() || has_macro_members(class) {
                continue;
            }
            let Some(name) = class_name(class) else { continue };
            let members = class_members(class);
            let Some(destructor) =
                members.iter().find(|m| m.name().is_some_and(|n| n.kind() == DESTRUCTOR_NAME))
            else {
                continue;
            };
            let user_provided =
                destructor.node.child(COMPOUND_STMT).is_some_and(|b| b.children().next().is_some());
            if !user_provided || !members.iter().any(crate::cxx::Member::is_data) {
                continue;
            }
            let copies = members.iter().any(|m| {
                let Some(n) = m.name() else { return false };
                let Some(f) = m.function else { return false };
                let own = params(f).first().is_some_and(|p| takes_own_class(*p, name));
                (n.kind() == NAME && n.text() == name && own)
                    || (n.kind() == OPERATOR_NAME && n.child_token(tx0_cpp::kind::EQ).is_some())
            });
            if copies {
                continue;
            }
            let Some(at) = destructor.name() else { continue };
            let name = String::from_utf8_lossy(name);
            cx.report(at, format!("`{name}` has a destructor but no copy constructor or copy assignment"))
                .note("declare both, as defined, `= default` or `= delete`, so that copies do not share what the destructor frees")
                .emit();
        }
    }
}

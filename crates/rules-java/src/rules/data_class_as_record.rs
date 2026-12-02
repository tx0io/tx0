use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{
    CLASS_DECL, CONSTRUCTOR_DECL, DECLARATOR, FIELD_DECL, FINAL_KW, METHOD_DECL, NAME, PRIVATE_KW,
    RETURN_STMT, STATIC_KW,
};
use tx0_syntax::SyntaxNode;

use crate::decl;

/// A class whose fields are all private and final, set once by a constructor and read by
/// getters, is what a record is. The record also gets `equals`, `hashCode` and `toString`
/// that follow its fields, which hand-written ones easily stop doing.
///
/// Reported is a `final` class without annotations or supertypes, with at least one
/// instance field, all of them `private final` without initializer, one constructor that
/// takes as many parameters as there are fields, and no methods other than getters without
/// parameters and `equals`, `hashCode` and `toString`.
///
/// Not reported where the build file names a Java before 16.
pub(crate) struct DataClassAsRecord(RuleInfo);

impl DataClassAsRecord {
    pub(crate) fn new() -> Self {
        Self(info(
            "data-class-as-record",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a final class only holds private final fields set by its constructor and read by getters, which a record declares in one line",
        ))
    }
}

impl Default for DataClassAsRecord {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DataClassAsRecord {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 16) {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_modifier(class, FINAL_KW) || decl::annotations(class).next().is_some() {
                continue;
            }
            if decl::supertypes(class).next().is_some() || class.child(tx0_java::kind::TYPE_PARAMS).is_some()
            {
                continue;
            }
            if data_class(class) {
                found.push(class);
            }
        }
        for class in found {
            cx.report(class.child(NAME).unwrap_or(class), "this class only carries data, as a record would")
                .emit();
        }
    }
}

/// Whether a class has only private final fields, one constructor for all of them and
/// getters.
fn data_class(class: SyntaxNode<'_>) -> bool {
    let mut fields = 0;
    let mut constructors = Vec::new();
    for member in decl::members(class) {
        let kind = member.kind();
        if kind == FIELD_DECL {
            if decl::has_modifier(member, STATIC_KW) {
                continue;
            }
            if !decl::has_modifier(member, PRIVATE_KW) || !decl::has_modifier(member, FINAL_KW) {
                return false;
            }
            for declarator in member.children().filter(|d| d.kind() == DECLARATOR) {
                if declarator.child_token(tx0_java::kind::EQ).is_some() {
                    return false;
                }
                fields += 1;
            }
        } else if kind == CONSTRUCTOR_DECL {
            constructors.push(member);
        } else if kind == METHOD_DECL {
            if decl::has_modifier(member, STATIC_KW) {
                continue;
            }
            let name = decl::name(member).unwrap_or_default();
            let object = matches!(name, b"equals" | b"hashCode" | b"toString");
            let getter = decl::parameters(member).is_empty()
                && decl::body(member).is_some_and(|b| {
                    b.children().count() == 1 && b.first_child().is_some_and(|s| s.kind() == RETURN_STMT)
                });
            if !object && !getter {
                return false;
            }
        } else if kind != tx0_java::kind::SEMICOLON {
            return false;
        }
    }
    fields > 0 && constructors.len() == 1 && decl::parameters(constructors[0]).len() == fields
}

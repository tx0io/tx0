use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ABSTRACT_KW, CLASS_BODY, CLASS_DECL, CONSTRUCTOR_DECL, EXTENDS_CLAUSE, FIELD_DECL, IMPLEMENTS_CLAUSE,
    INITIALIZER, METHOD_DECL, NAME, SOURCE_FILE, STATIC_KW,
};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{annotated, has_modifier, name_of};

/// A class with only static members is a holder of functions and constants; nobody is meant
/// to make an instance of it. Without a constructor of its own, though, it gets a public one
/// from the compiler, and `new Strings()` compiles. A private constructor says how the
/// class is meant to be used.
///
/// Reported for top-level classes with at least one method, whose members are all static,
/// that declare no constructor and neither extend nor implement anything. Abstract classes
/// and annotated classes, which frameworks may instantiate, are left alone.
pub(crate) struct UtilityClassConstructor(RuleInfo);

impl UtilityClassConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-holder-instantiable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class with only static members can be instantiated through its default constructor",
        ))
    }
}

impl Default for UtilityClassConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UtilityClassConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if class.parent().is_none_or(|p| p.kind() != SOURCE_FILE)
                || class.child(EXTENDS_CLAUSE).is_some()
                || class.child(IMPLEMENTS_CLAUSE).is_some()
                || has_modifier(class, ABSTRACT_KW)
                || annotated(class, &[])
            {
                continue;
            }
            let Some(body) = class.child(CLASS_BODY) else { continue };
            let members: Vec<_> = body.children().collect();
            // A program's entry class is left alone too.
            let has_method = members.iter().any(|m| m.kind() == METHOD_DECL)
                && !members.iter().any(|m| m.kind() == METHOD_DECL && name_of(*m) == Some("main"));
            let all_static = members.iter().all(|m| {
                let kind = m.kind();
                if kind == CONSTRUCTOR_DECL {
                    return false;
                }
                if kind == METHOD_DECL || kind == FIELD_DECL {
                    return has_modifier(*m, STATIC_KW);
                }
                if kind == INITIALIZER {
                    return m.child_token(STATIC_KW).is_some();
                }
                // Nested types are static members or inner classes; neither needs an instance here.
                true
            });
            if has_method && all_static {
                found.push((class, name_of(class).unwrap_or("this class").to_owned()));
            }
        }
        for (class, name) in found {
            cx.report(
                class.child(NAME).unwrap_or(class),
                format!("`{name}` has only static members but a public default constructor"),
            )
            .emit();
        }
    }
}

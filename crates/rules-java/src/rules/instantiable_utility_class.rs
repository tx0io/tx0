use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, EXTENDS_CLAUSE, FIELD_DECL, IMPLEMENTS_CLAUSE, INITIALIZER,
    METHOD_DECL, NAME, PRIVATE_KW, STATIC_KW,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{annotated, name_of};
use crate::decl::{has_modifier, members, owner_type};

/// A class whose members are all `static` and that declares no constructor still gets the
/// implicit public one: callers can create instances that serve no purpose, and the class
/// reads as if it were meant to be instantiated. A `private` constructor says it is not.
///
/// Reported for top-level and non-private nested classes with at least one static method,
/// only static members, no constructor, and no `extends` or `implements` clause. Classes
/// with a `main` method, which are programs rather than holders, and annotated classes,
/// which frameworks may instantiate, are left alone.
pub(crate) struct InstantiableUtilityClass(RuleInfo);

impl InstantiableUtilityClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "instantiable-utility-class",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class with only static members has an implicit public constructor",
        ))
    }
}

impl Default for InstantiableUtilityClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstantiableUtilityClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if has_modifier(class, ABSTRACT_KW)
                || class.child(EXTENDS_CLAUSE).is_some()
                || class.child(IMPLEMENTS_CLAUSE).is_some()
                || annotated(class, &[])
            {
                continue;
            }
            if owner_type(class).is_some()
                && (!has_modifier(class, STATIC_KW) || has_modifier(class, PRIVATE_KW))
            {
                continue;
            }
            let all: Vec<_> = members(class).collect();
            let relevant = |m: &&tx0_syntax::SyntaxNode<'_>| {
                [METHOD_DECL, FIELD_DECL, INITIALIZER, CONSTRUCTOR_DECL].contains(&m.kind())
            };
            let parts: Vec<_> = all.iter().filter(relevant).collect();
            let has_method = parts.iter().any(|m| m.kind() == METHOD_DECL)
                && !parts.iter().any(|m| m.kind() == METHOD_DECL && name_of(**m) == Some("main"));

            let only_static =
                parts.iter().all(|m| m.kind() != CONSTRUCTOR_DECL && has_modifier(**m, STATIC_KW));
            if !has_method || !only_static {
                continue;
            }
            let Some(name) = class.child(NAME) else { continue };
            let text = cx.text_of(name).to_owned();
            cx.report(name, format!("`{text}` has only static members but can be instantiated"))
                .note("declare a private constructor")
                .emit();
        }
    }
}

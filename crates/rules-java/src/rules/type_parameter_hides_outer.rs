use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, INTERFACE_DECL, METHOD_DECL, RECORD_DECL, TYPE_PARAM, TYPE_PARAMS};

use crate::decl;

/// In `class Box<T> { <T> T unwrap(T other) }` the method's `T` hides the class's `T`, so
/// inside the method `T` is a different type that only shares the name. It is usually
/// meant to be the class's type parameter, and declaring it again breaks the link.
///
/// Reported is a type parameter of a method with the name of a type parameter of an
/// enclosing class.
pub(crate) struct TypeParameterHidesOuter(RuleInfo);

impl TypeParameterHidesOuter {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-parameter-hides-outer",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method declares a type parameter with the name of a type parameter of its class",
        ))
    }
}

impl Default for TypeParameterHidesOuter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeParameterHidesOuter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(params) = method.child(TYPE_PARAMS) else { continue };
            let mut outer: Vec<&[u8]> = Vec::new();
            for class in
                method.ancestors().filter(|a| [CLASS_DECL, INTERFACE_DECL, RECORD_DECL].contains(&a.kind()))
            {
                if let Some(list) = class.child(TYPE_PARAMS) {
                    outer.extend(list.children().filter(|c| c.kind() == TYPE_PARAM).filter_map(decl::name));
                }
                if decl::has_modifier(class, tx0_java::kind::STATIC_KW) || class.kind() != CLASS_DECL {
                    break;
                }
            }
            if decl::has_modifier(method, tx0_java::kind::STATIC_KW) {
                continue;
            }
            for param in params.children().filter(|p| p.kind() == TYPE_PARAM) {
                let Some(name) = decl::name(param) else { continue };
                if outer.contains(&name) {
                    found.push((
                        param,
                        format!("`{}` hides the type parameter of the class", String::from_utf8_lossy(name)),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

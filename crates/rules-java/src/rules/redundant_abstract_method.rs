use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, IMPLEMENTS_CLAUSE, INTERFACE_DECL, METHOD_DECL, NAME};

use crate::decl;

/// An abstract class inherits the abstract methods of the interfaces it implements. A
/// declaration that repeats one, with the same name and parameters, adds nothing but a
/// second place to keep in step.
///
/// Reported is an abstract method without annotations of an abstract class that has the
/// same name and number of parameters as a method of an interface declared in this file
/// that the class implements directly.
pub(crate) struct RedundantAbstractMethod(RuleInfo);

impl RedundantAbstractMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-abstract-method",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an abstract class declares again an abstract method of an interface of this file that it implements",
        ))
    }
}

impl Default for RedundantAbstractMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantAbstractMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_modifier(class, ABSTRACT_KW) {
                continue;
            }
            let interfaces: Vec<_> = class
                .child(IMPLEMENTS_CLAUSE)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter_map(decl::simple_name)
                .filter_map(|n| super::local_types::declared(cx, n))
                .filter(|d| d.kind() == INTERFACE_DECL)
                .collect();
            if interfaces.is_empty() {
                continue;
            }
            for method in decl::members(class)
                .filter(|m| m.kind() == METHOD_DECL && decl::has_modifier(*m, ABSTRACT_KW))
            {
                if decl::annotations(method).any(|a| a != b"Override") {
                    continue;
                }
                let name = decl::name(method);
                let params = decl::parameters(method).len();
                let repeated = interfaces.iter().any(|i| {
                    decl::members(*i).any(|m| {
                        m.kind() == METHOD_DECL
                            && decl::name(m) == name
                            && decl::parameters(m).len() == params
                            && decl::body(m).is_none()
                    })
                });
                if repeated {
                    found.push(method);
                }
            }
        }
        for method in found {
            cx.report(
                method.child(NAME).unwrap_or(method),
                "this abstract method repeats one of an implemented interface",
            )
            .emit();
        }
    }
}

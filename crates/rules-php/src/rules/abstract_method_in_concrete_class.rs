use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ABSTRACT_KW, CLASS_BODY, CLASS_DECL, METHOD_DECL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{declared_name, has_modifier};

/// An abstract method in a class that is not declared `abstract` is a fatal error when the
/// class is loaded. Either the class is meant to be abstract, or the method needs a body.
pub(crate) struct AbstractMethodInConcreteClass(RuleInfo);

impl AbstractMethodInConcreteClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "abstract-method-in-concrete-class",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a class that is not abstract declares an abstract method",
        ))
    }
}

impl Rule for AbstractMethodInConcreteClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            if !has_modifier(method, ABSTRACT_KW) {
                continue;
            }
            let Some(class) =
                method.parent().filter(|b| b.kind() == CLASS_BODY).and_then(tx0_syntax::SyntaxNode::parent)
            else {
                continue;
            };
            if class.kind() != CLASS_DECL || has_modifier(class, ABSTRACT_KW) {
                continue;
            }
            let (Some(name), Some(class_name)) = (declared_name(method), declared_name(class)) else {
                continue;
            };
            let (m, c) = (
                String::from_utf8_lossy(name.text()).into_owned(),
                String::from_utf8_lossy(class_name.text()).into_owned(),
            );
            cx.report(name, format!("`{m}` is abstract, but the class `{c}` is not"))
                .note("PHP refuses to load the class; declare the class abstract or give the method a body")
                .emit();
        }
    }
}

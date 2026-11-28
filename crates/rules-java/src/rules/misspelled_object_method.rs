use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, NAME, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, is_method, parameters, return_type};
use crate::scope::{Scopes, type_child};
use crate::types::{STRING, Type, declared_type};

/// `public int hashcode()`, `public String tostring()` and `public boolean equal(Object o)`
/// look like the methods of `Object` but do not override them, because of the spelling.
/// The class keeps the inherited behavior, and the method is called only where it is
/// called by name.
///
/// The return and parameter types must be those of the method of `Object`.
pub(crate) struct MisspelledObjectMethod(RuleInfo);

impl MisspelledObjectMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "misspelled-object-method",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method named like `hashCode`, `toString` or `equals` but spelled differently",
        ))
    }
}

impl Default for MisspelledObjectMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MisspelledObjectMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for method in cx.nodes_of(METHOD_DECL) {
            if has_modifier(method, STATIC_KW) {
                continue;
            }
            let returns = return_type(method).and_then(|t| declared_type(&scopes, t));
            let meant = if is_method(method, "hashcode", 0) && returns == Some(Type::Int) {
                "hashCode"
            } else if is_method(method, "tostring", 0) && returns == Some(STRING) {
                "toString"
            } else if is_method(method, "equal", 1)
                && returns == Some(Type::Boolean)
                && type_child(parameters(method)[0]).and_then(|t| declared_type(&scopes, t))
                    == Some(Type::Class("java.lang.Object"))
            {
                "equals"
            } else {
                continue;
            };
            let Some(name) = method.child(NAME) else { continue };
            let written = cx.text_of(name).to_owned();
            cx.report(name, format!("`{written}` does not override `{meant}`"))
                .note(format!("`Object.{meant}` is spelled differently"))
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, ENUM_DECL, METHOD_DECL, NAME, NATIVE_KW, RECORD_DECL, STATIC_KW};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{has_modifier, name_of};

/// `public void Account() { ... }` in class `Account` looks like a constructor but declares
/// a method, because of its return type. The fields it was meant to set up stay at their
/// defaults, and the method runs only if someone calls it. Static and native methods, which
/// no constructor could be, are left alone. A few class libraries name an ordinary method
/// after its class on purpose, so the rule is not in the default tier.
pub(crate) struct MethodNamedLikeClass(RuleInfo);

impl MethodNamedLikeClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-named-like-class",
            Tier::Recommended,
            Level::Warning,
            &["bug", "smell"],
            "a method has the name of its class, so it is not a constructor",
        ))
    }
}

impl Default for MethodNamedLikeClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MethodNamedLikeClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(class) = method.parent().and_then(tx0_syntax::SyntaxNode::parent) else { continue };
            let not_constructor = has_modifier(method, STATIC_KW) || has_modifier(method, NATIVE_KW);
            if ![CLASS_DECL, ENUM_DECL, RECORD_DECL].contains(&class.kind()) || not_constructor {
                continue;
            }
            if let (Some(name), Some(class_name)) = (name_of(method), name_of(class))
                && name == class_name
            {
                found.push((method, name.to_owned()));
            }
        }
        for (method, name) in found {
            cx.report(
                method.child(NAME).unwrap_or(method),
                format!("`{name}` is a method, not a constructor, since it declares a return type"),
            )
            .emit();
        }
    }
}

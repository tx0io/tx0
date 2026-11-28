use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, NAME, NATIVE_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, name, owner_type, parameters, returns_void};

/// `public void Account() { ... }` in class `Account` is a method, not a constructor: the
/// return type makes it one. `new Account()` runs the implicit constructor and never this
/// code. Usually the return type was added by mistake.
///
/// Reported are methods without parameters, named exactly like their class, that return
/// `void` and are not `native`; a method that returns a value or takes parameters under the
/// class's name is often deliberate, as in factories and the entry points of native loops.
pub(crate) struct MethodNamedLikeClass(RuleInfo);

impl MethodNamedLikeClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-named-like-class",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `void` method is named like its class, so it is not the constructor it looks like",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(class) = owner_type(method) else { continue };
            let plain = parameters(method).is_empty() && !has_modifier(method, NATIVE_KW);
            if name(method).is_none() || name(method) != name(class) || !returns_void(method) || !plain {
                continue;
            }
            let Some(method_name) = method.child(NAME) else { continue };
            let text = cx.text_of(method_name).to_owned();
            cx.report(method_name, format!("`{text}` is a method, not a constructor"))
                .note("constructors have no return type; `new` never runs this code")
                .emit();
        }
    }
}

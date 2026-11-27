use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CLASS_BODY, CLASS_DECL, METHOD_DECL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::declared_name;

/// A method named like its class, in a class without `__construct`: PHP 4 ran such a
/// method as the constructor, and PHP 8 no longer does, so code written that way leaves
/// new objects uninitialized. Classes in a namespace never had such constructors and are
/// left alone.
pub(crate) struct ClassNamedMethod(RuleInfo);

impl ClassNamedMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-named-method",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method named like its class is no longer run as the constructor",
        ))
    }
}

impl Rule for ClassNamedMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // PHP 4 constructors never applied to classes in a namespace.
        if cx.nodes_of(tx0_php::kind::NAMESPACE_DECL).next().is_some() {
            return;
        }
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(class_name) = declared_name(class) else { continue };
            let Some(body) = class.child(CLASS_BODY) else { continue };
            let methods: Vec<_> = body.children().filter(|m| m.kind() == METHOD_DECL).collect();
            let named = |m: &tx0_syntax::SyntaxNode<'_>, text: &[u8]| {
                declared_name(*m).is_some_and(|n| n.text().eq_ignore_ascii_case(text))
            };
            if methods.iter().any(|m| named(m, b"__construct")) {
                continue;
            }
            let Some(method) = methods.iter().find(|m| named(m, class_name.text())) else { continue };
            let Some(name) = declared_name(*method) else { continue };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("`{text}` is named like its class but is not a constructor"))
                .note("PHP 8 runs only `__construct` when an object is created; rename the method")
                .emit();
        }
    }
}

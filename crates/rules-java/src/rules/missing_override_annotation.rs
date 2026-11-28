use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{METHOD_DECL, STATIC_KW};

use crate::decl;
use crate::scope::type_child;

/// `@Override` makes the compiler check that a method really overrides one; without it, a
/// misspelled or mistyped `equals(Point other)` silently becomes an overload. The methods
/// of `Object` are the ones overridden everywhere.
///
/// Reported is `equals(Object)`, `hashCode()`, `toString()`, `clone()` and `finalize()`
/// without `@Override`, in classes, enums and records.
pub(crate) struct MissingOverrideAnnotation(RuleInfo);

impl MissingOverrideAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-override-annotation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method that overrides a method of Object lacks @Override",
        ))
    }
}

impl Default for MissingOverrideAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingOverrideAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if decl::annotated(method, "Override") || decl::has_modifier(method, STATIC_KW) {
                continue;
            }
            let Some(owner) = decl::owner_type(method) else { continue };
            if owner.kind() == tx0_java::kind::INTERFACE_DECL {
                continue;
            }
            let object_param = || {
                decl::parameters(method).first().and_then(|p| type_child(*p)).and_then(decl::simple_name)
                    == Some(b"Object")
            };
            let overrides = (decl::is_method(method, "equals", 1) && object_param())
                || decl::is_method(method, "hashCode", 0)
                || decl::is_method(method, "toString", 0)
                || decl::is_method(method, "clone", 0)
                || (decl::is_method(method, "finalize", 0) && decl::returns_void(method));
            if overrides {
                found.push((
                    method.child(tx0_java::kind::NAME).unwrap_or(method),
                    format!(
                        "`{}` overrides a method of `Object` without `@Override`",
                        decl::name_text(method)
                    ),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

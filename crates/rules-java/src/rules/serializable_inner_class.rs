use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, STATIC_KW};

use crate::decl;

/// An inner class that is not `static` holds a hidden reference to its outer object, and
/// serialization follows it. When the outer class is not serializable, writing the inner
/// object throws a `NotSerializableException`; when it is, the whole outer object is
/// written along. The `java.io.Serializable` documentation and the serialization
/// specification advise against serializing inner classes for this reason.
///
/// Reported is a member class that implements `Serializable`, is not `static`, and is
/// declared in a class.
pub(crate) struct SerializableInnerClass(RuleInfo);

impl SerializableInnerClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "serializable-inner-class",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a serializable inner class is not static, so serializing it also serializes its outer object",
        ))
    }
}

impl Default for SerializableInnerClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SerializableInnerClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if decl::has_modifier(class, STATIC_KW) || !decl::has_supertype(class, "Serializable") {
                continue;
            }
            let Some(outer) = decl::owner_type(class).filter(|o| o.kind() == CLASS_DECL) else { continue };
            let message = if decl::has_supertype(outer, "Serializable") {
                "this inner class drags its outer object into every serialization; make it `static`"
            } else if decl::supertypes(outer).next().is_none() {
                "serializing this inner class fails, since its outer object is not serializable"
            } else {
                continue;
            };
            found.push((class.child(tx0_java::kind::NAME).unwrap_or(class), message));
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

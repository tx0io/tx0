use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, FINAL_KW, METHOD_DECL, PRIVATE_KW};

use crate::decl;

/// Serialization calls `readResolve` on the class of the object read, including methods
/// it inherits, but a `private` one is not inherited: an instance of a subclass is not
/// resolved, and a singleton gets a second instance. The serialization specification
/// suggests `protected` for classes that can be extended.
///
/// Reported is a private `readResolve()` in a class that is not final.
pub(crate) struct PrivateReadResolve(RuleInfo);

impl PrivateReadResolve {
    pub(crate) fn new() -> Self {
        Self(info(
            "private-read-resolve",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "readResolve of a class that can be extended is private, so subclasses do not inherit it",
        ))
    }
}

impl Default for PrivateReadResolve {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrivateReadResolve {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::is_method(method, "readResolve", 0) || !decl::has_modifier(method, PRIVATE_KW) {
                continue;
            }
            let Some(class) = decl::owner_type(method).filter(|c| c.kind() == CLASS_DECL) else { continue };
            if !decl::has_modifier(class, FINAL_KW) && !class.text().is_empty() {
                found.push((
                    method.child(tx0_java::kind::NAME).unwrap_or(method),
                    "a private `readResolve` is not inherited by subclasses",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

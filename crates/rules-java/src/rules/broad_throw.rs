use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, CLASS_TYPE, NEW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::syntax::one_line;

/// `throw new RuntimeException("not found")` gives callers nothing to tell this failure
/// from any other: they can only catch every exception of that kind. A specific class,
/// such as `IllegalArgumentException` or one of the program's own, can be caught on its
/// own.
pub(crate) struct BroadThrow(RuleInfo);

impl BroadThrow {
    pub(crate) fn new() -> Self {
        Self(info(
            "broad-throw",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-397"],
            "a `throw` creates an instance of a broad base class that callers cannot single out",
        ))
    }
}

impl Default for BroadThrow {
    fn default() -> Self {
        Self::new()
    }
}

const GENERIC: [&str; 4] =
    ["java.lang.Exception", "java.lang.RuntimeException", "java.lang.Throwable", "java.lang.Error"];

impl Rule for BroadThrow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[THROW_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for throw in cx.nodes_of(THROW_STMT) {
            let Some(new) = throw.first_child().filter(|n| n.kind() == NEW_EXPR) else { continue };
            let Some(ty) = new.child(CLASS_TYPE).filter(|_| new.child(CLASS_BODY).is_none()) else {
                continue;
            };
            if GENERIC.iter().any(|q| names_type(&scopes, ty, q)) {
                let name = one_line(cx, ty);
                cx.report(ty, format!("a generic `{name}` is thrown"))
                    .note("throw a class that callers can catch on its own")
                    .emit();
            }
        }
    }
}

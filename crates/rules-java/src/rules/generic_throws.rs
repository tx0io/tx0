use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, METHOD_DECL, THROWS_CLAUSE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{annotated, is_method, names_type};
use crate::scope::Scopes;
use crate::syntax::one_line;

/// `void load() throws Exception` tells callers that anything may go wrong, and makes them
/// catch or declare every checked exception, so that they cannot handle the failures that
/// actually happen on their own.
///
/// Methods annotated with `@Override` take their signature from the method they override,
/// and `main` is left alone.
pub(crate) struct GenericThrows(RuleInfo);

impl GenericThrows {
    pub(crate) fn new() -> Self {
        Self(info(
            "generic-throws",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-397"],
            "a method declares `throws Exception` or `throws Throwable`",
        ))
    }
}

impl Default for GenericThrows {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GenericThrows {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(throws) = method.child(THROWS_CLAUSE) else { continue };
            if annotated(method, "Override") || is_method(method, "main", 1) {
                continue;
            }
            for ty in throws.children().filter(|t| t.kind() == CLASS_TYPE) {
                if names_type(&scopes, ty, "java.lang.Exception")
                    || names_type(&scopes, ty, "java.lang.Throwable")
                {
                    let name = one_line(cx, ty);
                    cx.report(ty, format!("the method declares the generic `{name}`"))
                        .note("declare the exceptions it can actually throw")
                        .emit();
                }
            }
        }
    }
}

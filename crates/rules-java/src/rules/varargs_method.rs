use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CONSTRUCTOR_DECL, DOT3, METHOD_DECL};

/// A varargs parameter accepts any number of arguments, including none, and silently
/// creates an array on each call. Overloads with varargs resolve in surprising ways, and
/// `null` passed alone becomes the array rather than an element.
///
/// Reported is a method or constructor whose last parameter is declared with `...`,
/// except `main` and methods marked `@Override`, whose signature is given.
pub(crate) struct VarargsMethod(RuleInfo);

impl VarargsMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "variable-arity-parameter",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a method or constructor ends in a `...` parameter, so callers may pass any number of values",
        ))
    }
}

impl Default for VarargsMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VarargsMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL] {
            for method in cx.nodes_of(kind) {
                if crate::decl::annotated(method, "Override") || crate::decl::name(method) == Some(b"main") {
                    continue;
                }
                if let Some(param) =
                    crate::decl::parameters(method).last().filter(|p| p.tokens().any(|t| t.kind() == DOT3))
                {
                    found.push(*param);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for param in found {
            cx.report(param, "this parameter takes a variable number of arguments").emit();
        }
    }
}

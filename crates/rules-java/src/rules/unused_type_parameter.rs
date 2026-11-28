use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{METHOD_DECL, NAME_TOKENS, TYPE_PARAM, TYPE_PARAMS};

use crate::decl;

/// `<T> void clear()` declares a type parameter that no parameter, result or body refers
/// to. It constrains nothing, callers may supply it for no reason, and readers look for a
/// use that is not there.
///
/// Reported is a type parameter of a method whose name appears nowhere else in the method.
pub(crate) struct UnusedTypeParameter(RuleInfo);

impl UnusedTypeParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "idle-type-parameter",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a method declares a type parameter that it never uses",
        ))
    }
}

impl Default for UnusedTypeParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedTypeParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let Some(params) = method.child(TYPE_PARAMS) else { continue };
            for param in params.children().filter(|p| p.kind() == TYPE_PARAM) {
                let Some(name) = decl::name(param) else { continue };
                let used =
                    method.tokens().filter(|t| NAME_TOKENS.contains(t.kind()) && t.text() == name).count()
                        > 1;
                if !used {
                    found.push((
                        param,
                        format!("the type parameter `{}` is never used", String::from_utf8_lossy(name)),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

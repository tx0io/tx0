use tx0_cpp::kind::{MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};

use crate::facts::name_of;
use crate::scope::Scopes;
use crate::types::{Base, decl_type};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `++flag` on a `bool` set it to `true` and `flag--` was never allowed; C++17 removed the
/// increment as well. Assigning `true` says what is meant.
pub(crate) struct BoolIncrement(RuleInfo);

impl BoolIncrement {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-increment",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `bool` variable is incremented or decremented, which C++17 removed and which never meant counting",
        ))
    }
}

impl Default for BoolIncrement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolIncrement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("++") && !cx.text().contains("--") {
            return;
        }
        let scopes = Scopes::of(cx);
        for kind in [PREFIX_EXPR, POSTFIX_EXPR] {
            for expr in cx.nodes_of(kind) {
                if !expr.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2) {
                    continue;
                }
                let Some(decl) = expr.first_child().and_then(|o| scopes.decl_of(o)) else { continue };
                if !decl_type(&scopes, &decl).is_some_and(|t| t.derived.is_empty() && t.base == Base::Bool) {
                    continue;
                }
                let name = name_of(decl.name);
                cx.report(expr, format!("the `bool` `{name}` is incremented or decremented"))
                    .note("assign `true` or `false`")
                    .emit();
            }
        }
    }
}

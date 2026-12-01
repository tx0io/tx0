use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// A private function can be changed with all of its callers, so a parameter it ignores can go.
/// Overrides, operators and annotated functions are left alone, as their signature is given,
/// and so are parameters named `_` or starting with `unused`, and a parameter of a function
/// type with a receiver that the body calls as a member, `receiver.block()`.
pub(crate) struct UnusedParameter(RuleInfo);

impl UnusedParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-parameter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter of a private function is never read",
        ))
    }
}

impl Default for UnusedParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, PRIVATE_KW)
                || has_modifier(decl, OVERRIDE_KW)
                || has_modifier(decl, OPERATOR_KW)
                || !annotations(decl).is_empty()
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            for param in params(decl) {
                let Some(var) = scopes.declared_by(param) else { continue };
                if !var.reads.is_empty() || var.name.starts_with("unused") || var.name.starts_with('_') {
                    continue;
                }
                // A function type with a receiver is called as a member: `receiver.block()`.
                let with_receiver = declared_type(param).is_some_and(|t| {
                    let t = text(t).trim_start_matches("suspend").trim_start();
                    t.contains("->") && t.split('(').next().is_some_and(|head| head.trim_end().ends_with('.'))
                });
                let called_as_member = with_receiver
                    && body.descendants().any(|n| {
                        matches!(n.kind(), DOT_EXPR | SAFE_EXPR)
                            && n.parent().is_some_and(|p| p.kind() == CALL_EXPR)
                            && n.last_token().is_some_and(|t| token_text(t) == var.name)
                    });
                if called_as_member {
                    continue;
                }
                cx.report(
                    param.child(NAME).unwrap_or(param),
                    format!("the parameter `{}` is never read", var.name),
                )
                .emit();
            }
        }
    }
}

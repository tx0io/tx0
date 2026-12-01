use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// A private function can be changed with all of its callers, so a parameter it ignores can go.
/// Overrides, operators and annotated functions are left alone, as their signature is given,
/// and so are parameters named `_` or starting with `unused`. A parameter of a function type
/// with a receiver counts as read where the body calls it on a receiver, as `ext.block()`.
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
                if called_on_receiver(body, &var.name) {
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

/// Whether a body calls a function value of the given name on a receiver, as
/// `extension.block()`, which is how a parameter of a function type with a receiver runs.
fn called_on_receiver(body: tx0_syntax::SyntaxNode<'_>, name: &str) -> bool {
    body.tokens().any(|t| {
        t.text() == name.as_bytes()
            && t.prev_token().is_some_and(|p| matches!(p.text(), b"." | b"?."))
            && t.next_token().is_some_and(|n| matches!(n.text(), b"(" | b"{"))
    })
}

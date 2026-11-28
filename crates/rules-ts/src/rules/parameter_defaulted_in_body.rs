use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, EXPR_STMT, NAME_REF};

use super::{info, shape};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{constant, operation, same_tokens, unparen};

/// `function f(x) { x = x || 10; ... }` hides the default in the body, and `||` also
/// replaces `0` and `""`. `function f(x = 10)` shows it in the signature and replaces only
/// `undefined`.
///
/// Reported are first statements of a function body that assign a parameter its own value
/// or a literal with `||` or `??`.
pub(crate) struct ParameterDefaultedInBody(RuleInfo);

impl ParameterDefaultedInBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-defaulted-in-body",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a parameter gets a fallback value at the start of the body, which a default parameter value says in the signature",
        ))
    }
}

impl Default for ParameterDefaultedInBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterDefaultedInBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for function in shape::functions(cx).collect::<Vec<_>>() {
            let Some(first) = function
                .child(BLOCK)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .filter(|s| s.kind() == EXPR_STMT)
            else {
                continue;
            };
            let Some(assign) =
                first.first_child().map(unparen).and_then(operation).filter(|o| o.operator == "=")
            else {
                continue;
            };
            let target = unparen(assign.left);
            if target.kind() != NAME_REF {
                continue;
            }
            let Some(fallback) =
                operation(unparen(assign.right)).filter(|o| matches!(o.operator, "||" | "??"))
            else {
                continue;
            };
            if !same_tokens(unparen(fallback.left), target) || constant(fallback.right).is_none() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(target) else { continue };
            if scopes.bindings(var).any(|b| b.kind == BindingKind::Parameter) {
                cx.report(first, "this fallback belongs in the signature as a default parameter value")
                    .emit();
            }
        }
    }
}

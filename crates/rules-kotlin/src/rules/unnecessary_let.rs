use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `user?.let { it.save() }` is `user?.save()`, and `name.let { it.trim() }` is `name.trim()`.
/// The lambda adds a level of reading for nothing.
pub(crate) struct UnnecessaryLet(RuleInfo);

impl UnnecessaryLet {
    pub(crate) fn new() -> Self {
        Self(info(
            "unnecessary-let",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`let` only calls a member on its argument, which a plain or safe call does directly",
        ))
    }
}

impl Default for UnnecessaryLet {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnnecessaryLet {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("let") || call.receiver().is_none() || call.arg_count() != 0 {
                continue;
            }
            let lambdas = call.lambdas();
            let [lambda] = lambdas.as_slice() else { continue };
            let param = match lambda.child(LAMBDA_PARAMS) {
                None => "it".to_owned(),
                Some(params) => {
                    let all: Vec<_> = params.children().filter(|c| c.kind() == PARAM).collect();
                    match all.as_slice() {
                        [only] if declared_type(*only).is_none() => {
                            only.child(NAME).map(|n| text(n).to_owned()).unwrap_or_default()
                        }
                        _ => continue,
                    }
                }
            };
            let statements = statements(*lambda);
            let [statement] = statements.as_slice() else { continue };
            let Some(inner) = Call::of(*statement) else { continue };
            let Some(receiver) = inner.receiver() else { continue };
            if receiver.kind() != NAME_REF || text(receiver) != param || inner.callee.kind() != DOT_EXPR {
                continue;
            }
            let uses = statement.descendants().filter(|n| n.kind() == NAME_REF && text(*n) == param).count();
            if uses != 1 {
                continue;
            }
            cx.report(call.callee, "`let` only calls a member on its argument")
                .note("call it directly, with `?.` if the receiver may be null")
                .emit();
        }
    }
}

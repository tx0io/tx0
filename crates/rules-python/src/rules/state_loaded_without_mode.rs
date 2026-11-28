use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, RETURN_STMT, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{enclosing_function, imports_from, method_call};
use crate::defs::own_nodes;
use crate::syntax::same_tokens;

use super::info;

/// Layers such as dropout and batch normalization behave differently in training and in
/// evaluation. After loading weights for inference, a model left in training mode gives
/// different, noisy results; calling `model.eval()` or `model.train()` after loading says
/// which mode the weights are used in. A model that the function returns is not reported.
pub(crate) struct StateLoadedWithoutMode(RuleInfo);

impl StateLoadedWithoutMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-loaded-without-mode",
            Tier::Strict,
            Level::Note,
            &["bug"],
            "a model's weights are loaded with `load_state_dict` and the function never picks `eval()` or `train()` mode",
        ))
    }
}

impl Default for StateLoadedWithoutMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StateLoadedWithoutMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("load_state_dict") || !imports_from(cx, "torch") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((model, b"load_state_dict")) = method_call(call) else { continue };
            if model.text() == b"self" {
                continue;
            }
            let Some(function) = enclosing_function(call) else { continue };
            let chosen = own_nodes(function).any(|n| match method_call(n) {
                Some((other, method)) => {
                    matches!(method, b"eval" | b"train" | b"requires_grad_") && same_tokens(other, model)
                }
                None => {
                    n.kind() == RETURN_STMT
                        && n.first_child().is_some_and(|v| {
                            same_tokens(v, model)
                                || v.kind() == TUPLE_EXPR && v.children().any(|item| same_tokens(item, model))
                        })
                }
            });
            if !chosen {
                cx.report(
                    call,
                    "the weights are loaded but neither `eval()` nor `train()` is called afterwards",
                )
                .emit();
            }
        }
    }
}

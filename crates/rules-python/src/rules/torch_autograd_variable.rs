use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::calls_named;

use super::info;

/// Since `PyTorch` 0.4 tensors track gradients themselves and `Variable(t)` simply returns a
/// tensor. `torch.tensor(data, requires_grad=True)` or `t.requires_grad_()` say the same
/// without the deprecated class.
pub(crate) struct TorchAutogradVariable(RuleInfo);

impl TorchAutogradVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "torch-autograd-variable",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "`torch.autograd.Variable` wraps a tensor, a wrapper that has done nothing since PyTorch 0.4",
        ))
    }
}

impl Default for TorchAutogradVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TorchAutogradVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Variable") {
            return;
        }
        let mut scopes = None;
        for (call, _) in
            calls_named(cx, &mut scopes, &["torch.autograd.Variable", "torch.autograd.variable.Variable"])
        {
            let Some(callee) = call.first_child() else { continue };
            cx.report(callee, "`Variable` is deprecated; tensors carry `requires_grad` themselves").emit();
        }
    }
}

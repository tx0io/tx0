use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};

/// `torch.load(path)`: without `weights_only=True`, `PyTorch` reads a checkpoint with
/// `pickle`, which runs any code the file names, so loading a model from someone else
/// can take over the program (CWE-502). `PyTorch` 2.6 made `weights_only=True` the
/// default, but code that must run on older versions, or that passes `False`, is open.
///
/// Calls with `weights_only=True` are left alone, and so are calls that pass `**kwargs`.
pub(crate) struct TorchLoadUnrestricted(RuleInfo);

impl TorchLoadUnrestricted {
    pub(crate) fn new() -> Self {
        Self(info(
            "torch-load-unrestricted",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "`torch.load` may unpickle code from the file",
        ))
    }
}

impl Default for TorchLoadUnrestricted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TorchLoadUnrestricted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["torch.load"]) {
            let Some(args) = Args::of(call) else { continue };
            let message = match args.keyword("weights_only").map(keyword_constant) {
                Some(Some(Keyword::False)) => {
                    "`torch.load` with `weights_only=False` runs any code the file names"
                }
                Some(_) => continue,
                None if args.unpacked => continue,
                None => "`torch.load` without `weights_only=True` may run code the file names",
            };
            cx.report(call, message).note("pass `weights_only=True` unless the file is fully trusted").emit();
        }
    }
}

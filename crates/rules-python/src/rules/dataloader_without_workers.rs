use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// By default a `DataLoader` loads and transforms every batch in the main process, between
/// training steps, which often leaves the GPU waiting. `num_workers` says how many worker
/// processes prepare batches ahead; `0` keeps the default and says so.
pub(crate) struct DataloaderWithoutWorkers(RuleInfo);

impl DataloaderWithoutWorkers {
    pub(crate) fn new() -> Self {
        Self(info(
            "dataloader-without-workers",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a PyTorch `DataLoader` is made without `num_workers`, so batches are loaded in the training process",
        ))
    }
}

impl Default for DataloaderWithoutWorkers {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DataloaderWithoutWorkers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("DataLoader") {
            return;
        }
        let mut scopes = None;
        let names = ["torch.utils.data.DataLoader", "torch.utils.data.dataloader.DataLoader"];
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("num_workers").is_none() && !args.unpacked {
                cx.report(call, "this `DataLoader` loads batches in the main process without `num_workers`")
                    .emit();
            }
        }
    }
}

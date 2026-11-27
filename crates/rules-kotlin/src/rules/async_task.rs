use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `AsyncTask` holds its enclosing activity while it runs, loses its result on configuration
/// changes and runs tasks one at a time by default. Android deprecated it; coroutines, or
/// `java.util.concurrent` executors, replace it.
pub(crate) struct AsyncTaskUse(RuleInfo);

impl AsyncTaskUse {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-task",
            Tier::Recommended,
            Level::Warning,
            &["smell", "android"],
            "a class extends `AsyncTask`, which Android deprecated for leaking and losing work",
        ))
    }
}

impl Default for AsyncTaskUse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncTaskUse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(SUPERTYPE_LIST) {
            for supertype in node.children() {
                let Some(ty) = supertype.children().find(|c| is_type(c.kind())) else { continue };
                if type_name(ty) != Some("AsyncTask") {
                    continue;
                }
                cx.report(ty, "`AsyncTask` is deprecated").note("use coroutines or an executor").emit();
            }
        }
    }
}

use crate::syntax::{Call, calls_named, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `items.Where(p).First()` builds an extra iterator; `items.First(p)` does the same in one
/// step and reads more directly. The same holds for `FirstOrDefault`, `Last`,
/// `LastOrDefault`, `Single`, `SingleOrDefault`, `Any` and `Count`.
pub(crate) struct FilterBeforeTerminal(RuleInfo);

impl FilterBeforeTerminal {
    pub(crate) fn new() -> Self {
        Self(info(
            "filter-before-terminal",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`Where(...)` is followed by `First`, `Single`, `Any`, `Count` or a similar call without arguments, which takes the condition itself",
        ))
    }
}

impl Default for FilterBeforeTerminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FilterBeforeTerminal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(
            cx,
            &[
                "First",
                "FirstOrDefault",
                "Last",
                "LastOrDefault",
                "Single",
                "SingleOrDefault",
                "Any",
                "Count",
                "LongCount",
            ],
        ) {
            if call.arg_count() != 0 {
                continue;
            }
            let Some(inner) = call.receiver.map(unparen).and_then(Call::of) else { continue };
            if inner.named("Where") && inner.arg_count() == 1 {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`Where(...).{name}()` can pass the condition to `{name}`"))
                    .emit();
            }
        }
    }
}

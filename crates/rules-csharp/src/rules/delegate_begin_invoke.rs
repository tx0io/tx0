use crate::syntax::calls_named;
use crate::types::type_of;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The asynchronous `BeginInvoke` and `EndInvoke` of delegates throw
/// `PlatformNotSupportedException` on .NET Core and every later .NET. `Task.Run(() =>
/// handler(...))` runs the delegate on the thread pool on every runtime. Calls on controls,
/// as in Windows Forms, are a different method and are left alone.
pub(crate) struct DelegateBeginInvoke(RuleInfo);

impl DelegateBeginInvoke {
    pub(crate) fn new() -> Self {
        Self(info(
            "delegate-begin-invoke",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a delegate is called asynchronously with `BeginInvoke`, which .NET Core and later do not support",
        ))
    }
}

impl Default for DelegateBeginInvoke {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DelegateBeginInvoke {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["BeginInvoke"]) {
            let Some(receiver) = call.receiver else { continue };
            let Some(ty) = type_of(receiver) else { continue };
            if ty.starts_with("Action")
                || ty.starts_with("Func<")
                || ty.ends_with("Handler")
                || ty.ends_with("Delegate")
                || ty.starts_with("EventHandler")
            {
                cx.report(call.node, "`BeginInvoke` on a delegate throws on .NET Core and later")
                    .note("use `Task.Run`")
                    .emit();
            }
        }
    }
}

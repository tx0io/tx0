use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, STATIC_KW, USING_DIRECTIVE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls_named, has_attribute, has_modifier, name};

/// Windows Forms needs its UI thread to be a single-threaded COM apartment: clipboard,
/// drag and drop and the common dialogs fail or hang otherwise. The main thread gets that
/// apartment only when `Main` is marked `[STAThread]`. Reported is a `static Main` without
/// the attribute that starts a Windows Forms message loop with `Application.Run`, in a file
/// that imports `System.Windows.Forms`.
pub(crate) struct StaThreadMissing(RuleInfo);

impl StaThreadMissing {
    pub(crate) fn new() -> Self {
        Self(info(
            "sta-thread-missing",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the entry point of a Windows Forms application lacks the single-threaded apartment attribute",
        ))
    }
}

impl Default for StaThreadMissing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaThreadMissing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let forms = cx.nodes_of(USING_DIRECTIVE).any(|u| {
            let text = u.text();
            text.windows(20).any(|w| w == b"System.Windows.Forms")
        });
        if !forms {
            return;
        }
        for call in calls_named(cx, &["Run"]) {
            if !call.receiver_is(&["Application"]) {
                continue;
            }
            let Some(main) = call.node.ancestors().find(|a| a.kind() == METHOD_DECL) else { continue };
            if name(main) != Some(b"Main")
                || !has_modifier(main, STATIC_KW)
                || has_attribute(main, "STAThread")
            {
                continue;
            }
            cx.report(
                main.child(NAME).unwrap_or(main),
                "`Main` starts a Windows Forms message loop without `[STAThread]`",
            )
            .label(call.node, "message loop started here")
            .note("mark `Main` with `[STAThread]`")
            .emit();
        }
    }
}

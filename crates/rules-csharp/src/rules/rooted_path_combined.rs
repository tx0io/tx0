use crate::syntax::{calls_named, string_value};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Path.Combine(root, "/logs")` returns `"/logs"`: an argument that is rooted replaces the
/// path built so far. A leading separator in a literal part is almost always a mistake;
/// `Path.Join` concatenates without this rule, or the separator can be dropped.
pub(crate) struct RootedPathCombined(RuleInfo);

impl RootedPathCombined {
    pub(crate) fn new() -> Self {
        Self(info(
            "rooted-path-combined",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Path.Combine` is given a later argument that starts with a slash or drive, which discards everything before it",
        ))
    }
}

impl Default for RootedPathCombined {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RootedPathCombined {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Combine"]) {
            if !call.receiver_is(&["Path", "System.IO.Path"]) {
                continue;
            }
            for arg in call.arguments().skip(1) {
                let Some(value) = string_value(arg) else { continue };
                let bytes = value.as_bytes();
                let rooted = value.starts_with('/')
                    || value.starts_with('\\')
                    || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':');
                if rooted {
                    cx.report(arg, "this rooted part makes `Path.Combine` drop the parts before it").emit();
                }
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};

/// Files whose names start with a dot, such as `.env`, `.git/config` or `.npmrc`, often
/// hold credentials and configuration. A static file server that serves them hands those
/// to anyone who asks for the path.
///
/// Reported is the option `dotfiles: "allow"` in a call of `static` or `serveStatic`, as
/// Express and `serve-static` take it.
pub(crate) struct DotfilesServed(RuleInfo);

impl DotfilesServed {
    pub(crate) fn new() -> Self {
        Self(info(
            "dotfiles-served",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-538"],
            "a static file server is told to serve files whose names start with a dot",
        ))
    }
}

impl Default for DotfilesServed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DotfilesServed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["static", "serveStatic"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["static", "serveStatic"]) {
            for arg in calls::args(call) {
                let Some(value) = calls::property(arg, "dotfiles") else { continue };
                if calls::string(value).as_deref() == Some("allow") {
                    cx.report(value, "files such as `.env` and `.git` can be downloaded").emit();
                }
            }
        }
    }
}

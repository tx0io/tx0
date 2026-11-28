use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::Scopes;
use crate::syntax::Call;

/// `chroot(dir);` changes the root directory but not the working directory, which may
/// still be outside the new root and gives access to everything beneath it. `chdir("/")`
/// right after closes that.
pub(crate) struct ChrootWithoutChdir(RuleInfo);

impl ChrootWithoutChdir {
    pub(crate) fn new() -> Self {
        Self(info(
            "chroot-without-chdir",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-243"],
            "`chroot` is called without a `chdir` after it, so the working directory stays outside the jail",
        ))
    }
}

impl Default for ChrootWithoutChdir {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ChrootWithoutChdir {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["chroot"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"chroot"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let end = call.node.text_range().end;
            let changes_directory = function
                .descendants()
                .filter_map(Call::of)
                .any(|c| (c.name() == b"chdir" || c.name() == b"fchdir") && c.node.text_range().start >= end);
            if changes_directory || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.callee, "`chroot` is not followed by `chdir`")
                .note("the working directory may still be outside the new root; call `chdir(\"/\")` after it")
                .emit();
        }
    }
}

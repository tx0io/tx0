use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};

/// Angular sanitizes values bound into HTML, styles, URLs and scripts, unless they are
/// marked as trusted with `DomSanitizer.bypassSecurityTrust...`. A value marked that way
/// that holds anything from a user can run script in the page.
///
/// Reported are calls of `bypassSecurityTrustHtml`, `bypassSecurityTrustScript`,
/// `bypassSecurityTrustStyle`, `bypassSecurityTrustUrl` and
/// `bypassSecurityTrustResourceUrl` whose argument is not a string literal.
pub(crate) struct SanitizerBypass(RuleInfo);

impl SanitizerBypass {
    pub(crate) fn new() -> Self {
        Self(info(
            "sanitizer-bypass",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a computed value is marked as trusted, so Angular's sanitizer passes it through",
        ))
    }
}

impl Default for SanitizerBypass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SanitizerBypass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::imports_module(cx, |spec| spec.starts_with("@angular/")) {
            return;
        }
        let names = [
            "bypassSecurityTrustHtml",
            "bypassSecurityTrustScript",
            "bypassSecurityTrustStyle",
            "bypassSecurityTrustUrl",
            "bypassSecurityTrustResourceUrl",
        ];
        for call in calls::named(cx, &names) {
            let Some(value) = calls::args(call).first().copied() else { continue };
            if calls::string(value).is_none() {
                cx.report(value, "this value skips Angular's sanitizer").emit();
            }
        }
    }
}

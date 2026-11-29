use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::PACKAGE_CLAUSE;
use tx0_rule::{Context, Rule};

use super::info;

/// A file without a copyright or license notice at its top: when files are copied into
/// other projects, vendored or published apart from their repository, the notice is what
/// tells their readers under which terms they may be used. Projects that require it want
/// every file to carry it.
///
/// Reported are files whose comments before the `package` clause contain none of the
/// words `copyright`, `license` or `SPDX-License-Identifier`, in any case. Many projects
/// keep the notice in one file only, so the rule runs only when every rule is enabled.
pub(crate) struct MissingLicenseHeader(RuleInfo);

impl MissingLicenseHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-license-header",
            Tier::All,
            Level::Note,
            &["maintainability"],
            "a file has no copyright or license notice before its package clause",
        ))
    }
}

impl Default for MissingLicenseHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingLicenseHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(package) = cx.tree().root().child(PACKAGE_CLAUSE) else { return };
        let Some(header) = cx.text().get(..package.text_range().start as usize) else { return };
        let header = header.to_ascii_lowercase();
        if ["copyright", "license", "spdx-license-identifier"].iter().any(|w| header.contains(w)) {
            return;
        }
        let range = package.text_range();
        cx.report_span(
            Span::new(range.start, range.end),
            String::new(),
            "this file has no copyright or license notice",
        )
        .emit();
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{IDENT, IMPORT_SPEC, STRING};
use tx0_rule::{Context, Rule};

use super::info;

/// `import fmt "fmt"` names the import after the last element of its path, which is the
/// name it has anyway, so the alias only makes the reader check that it changes nothing.
///
/// Reported is an import whose explicit name equals the last element of its path, when
/// that element is an identifier and not a major version such as `v2`. The fix removes
/// the name and is safe.
pub(crate) struct RedundantImportAlias(RuleInfo);

impl RedundantImportAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-import-alias",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an import is given the name it has anyway",
        ))
    }
}

impl Default for RedundantImportAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantImportAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(IMPORT_SPEC) {
            let (Some(name), Some(path)) = (spec.child_token(IDENT), spec.child_token(STRING)) else {
                continue;
            };
            let quoted = path.text();
            let Some(inner) = quoted.get(1..quoted.len().saturating_sub(1)) else { continue };
            let last = inner.rsplit(|&b| b == b'/').next().unwrap_or(inner);
            let version = last.len() > 1 && last[0] == b'v' && last[1..].iter().all(u8::is_ascii_digit);
            if version || name.text() != last {
                continue;
            }
            let span = Span::new(name.text_range().start, path.text_range().start);
            cx.report(spec, format!("`{}` is the name of this import anyway", String::from_utf8_lossy(last)))
                .fix(Applicability::Safe, "remove the name", vec![Edit { span, replacement: String::new() }])
                .emit();
        }
    }
}

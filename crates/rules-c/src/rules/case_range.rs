use tx0_c::kind::{CASE_LABEL, DOT3};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `case 'a' ... 'z':` is a GNU extension that other compilers reject, and with spaces
/// left out around `...` it is read as a malformed number.
pub(crate) struct CaseRange(RuleInfo);

impl CaseRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-range",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `case` label names a range with `...`, an extension of GNU C",
        ))
    }
}

impl Default for CaseRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(CASE_LABEL).filter(|l| l.child_token(DOT3).is_some()).collect();
        for label in found {
            cx.report(label, "this `case` range is an extension of GNU C").emit();
        }
    }
}

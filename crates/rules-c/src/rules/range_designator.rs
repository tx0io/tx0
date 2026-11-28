use tx0_c::kind::{ARRAY_DESIGNATOR, DOT3};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int table[16] = { [0 ... 15] = -1 };` is a GNU extension that other compilers
/// reject.
pub(crate) struct RangeDesignator(RuleInfo);

impl RangeDesignator {
    pub(crate) fn new() -> Self {
        Self(info(
            "range-designator",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an initializer names a range of array elements with `[a ... b]`, an extension of GNU C",
        ))
    }
}

impl Default for RangeDesignator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RangeDesignator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(ARRAY_DESIGNATOR).filter(|d| d.child_token(DOT3).is_some()).collect();
        for designator in found {
            cx.report(designator, "a range designator is an extension of GNU C").emit();
        }
    }
}

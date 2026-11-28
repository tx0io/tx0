use tx0_c::kind::{ENUMERATOR, ENUMERATOR_LIST, EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `enum { RED, GREEN = 5, BLUE };`: when only some enumerators have values, the others
/// count on from the one before, and inserting an enumerator shifts values silently.
/// Giving a value to the first only, to all, or to none keeps the values predictable.
pub(crate) struct EnumPartlyInitialized(RuleInfo);

impl EnumPartlyInitialized {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-partly-initialized",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "some enumerators after the first are given values and others are not",
        ))
    }
}

impl Default for EnumPartlyInitialized {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumPartlyInitialized {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(ENUMERATOR_LIST).collect();
        for list in found {
            let enumerators: Vec<_> = list.children().filter(|c| c.kind() == ENUMERATOR).collect();
            let rest = enumerators.get(1..).unwrap_or(&[]);
            let valued = rest.iter().filter(|e| e.child_token(EQ).is_some()).count();
            if valued == 0 || valued == rest.len() || crate::syntax::has_directive(list) {
                continue;
            }
            let Some(first_valued) = rest.iter().find(|e| e.child_token(EQ).is_some()) else { continue };
            cx.report(*first_valued, "only some enumerators of this enum have values").emit();
        }
    }
}

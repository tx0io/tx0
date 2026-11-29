use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Since Kotlin 1.9 every enum has `entries`, a list made once. `values()` builds a new array
/// on each call. Reported for `Name.values()` where `Name` is an enum class of the file.
pub(crate) struct EnumValuesCall(RuleInfo);

impl EnumValuesCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "values-instead-of-entries",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`values()` of an enum is called, which copies the array of entries each time, where `entries` does not",
        ))
    }
}

impl Default for EnumValuesCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumValuesCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let enums: Vec<&str> =
            cx.nodes_of(CLASS_DECL).filter(|c| has_modifier(*c, ENUM_KW)).filter_map(name_of).collect();
        if enums.is_empty() {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("values") || call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            if receiver.kind() != NAME_REF || !enums.contains(&text(receiver)) {
                continue;
            }
            cx.report(node, format!("`{}.values()` copies the entries; `entries` does not", text(receiver)))
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{COMP_FOR, COMP_IF, DICT_COMP, LITERAL, NAME, STRING_LIT};
use tx0_rule::{Context, Rule};

use super::info;

/// `{k: 0 for k in keys}` gives every key the value `0`; `dict.fromkeys(keys, 0)` builds the same
/// dict and names the intent. Only immutable literals qualify, since `fromkeys` shares one
/// value between all keys.
pub(crate) struct ConstantDictComprehension(RuleInfo);

impl ConstantDictComprehension {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-dict-comprehension",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a dict comprehension maps every key to the same immutable literal, which `dict.fromkeys` says directly",
        ))
    }
}

impl Default for ConstantDictComprehension {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantDictComprehension {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comp in cx.nodes_of(DICT_COMP) {
            let mut parts: Vec<_> = comp.children().collect();
            if parts.first().is_some_and(|p| p.kind() == tx0_python::kind::DICT_ENTRY) {
                let entry = parts.remove(0);
                let mut pair: Vec<_> = entry.children().collect();
                pair.extend(parts);
                parts = pair;
            }
            let [key, value, rest @ ..] = parts.as_slice() else { continue };
            let [clause] = rest else { continue };
            if clause.kind() != COMP_FOR || rest.iter().any(|c| c.kind() == COMP_IF) {
                continue;
            }
            let Some(target) = clause.first_child() else { continue };
            let immutable =
                value.kind() == LITERAL || value.kind() == STRING_LIT && value.first_child().is_none();
            if immutable && key.kind() == NAME && target.kind() == NAME && key.text() == target.text() {
                cx.report(comp, "every key gets the same value; `dict.fromkeys` builds this").emit();
            }
        }
    }
}

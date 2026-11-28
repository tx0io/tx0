use tx0_c::kind::{FIELD_DECLARATOR, INIT_DECLARATOR, PARAM};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int l = 1;` or `x = O;`: in many fonts the letters are hard to tell from `1` and `0`,
/// so `l + 1` and `11` look alike.
pub(crate) struct ConfusableName(RuleInfo);

impl ConfusableName {
    pub(crate) fn new() -> Self {
        Self(info(
            "confusable-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable or parameter is named `l`, `O` or `I`, which read like the digits 1 and 0",
        ))
    }
}

impl Default for ConfusableName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConfusableName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [INIT_DECLARATOR, PARAM, FIELD_DECLARATOR] {
            for node in cx.nodes_of(kind) {
                let Some(declarator) =
                    node.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                else {
                    continue;
                };
                let Some(name) = crate::syntax::declarator_name_node(declarator) else { continue };
                if matches!(name.text(), b"l" | b"O" | b"I") {
                    found.push(name);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for name in found {
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("the name `{shown}` reads like a digit")).emit();
        }
    }
}

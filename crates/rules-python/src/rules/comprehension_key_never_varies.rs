use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_COMP, LITERAL, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{one_line, unparen};

/// `{"name": item for item in items}`: the key is the same for every element, so each one
/// replaces the last and the dict ends with one entry. The key was meant to depend on the
/// element, as in `{item.name: item for item in items}`.
pub(crate) struct ComprehensionKeyNeverVaries(RuleInfo);

impl ComprehensionKeyNeverVaries {
    pub(crate) fn new() -> Self {
        Self(info(
            "comprehension-key-never-varies",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a dict comprehension uses the same literal key for every element",
        ))
    }
}

impl Default for ComprehensionKeyNeverVaries {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComprehensionKeyNeverVaries {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DICT_COMP])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comp in cx.nodes_of(DICT_COMP) {
            let Some(key) = comp.first_child().and_then(tx0_syntax::SyntaxNode::first_child).map(unparen)
            else {
                continue;
            };
            let constant = key.kind() == LITERAL || (key.kind() == STRING_LIT && key.first_child().is_none());
            if !constant {
                continue;
            }
            let shown = one_line(cx, key);
            cx.report(key, format!("every element gets the key `{shown}`, so the dict ends with one entry"))
                .emit();
        }
    }
}

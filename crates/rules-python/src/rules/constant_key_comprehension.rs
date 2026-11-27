use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{DICT_COMP, DICT_ENTRY, LITERAL, STRING_LIT};
use tx0_rule::{Context, Rule};

use super::info;

/// `{"name": user for user in users}` writes every value under the key `"name"`, and the
/// result holds one entry: the last. A key that changes with the loop, such as `user.name`,
/// was meant. Reported are keys that are literals.
pub(crate) struct ConstantKeyComprehension(RuleInfo);

impl ConstantKeyComprehension {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-key-comprehension",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a dict comprehension uses the same constant key for every item, so only the last value is kept",
        ))
    }
}

impl Default for ConstantKeyComprehension {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantKeyComprehension {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for comp in cx.nodes_of(DICT_COMP) {
            let Some(key) = comp.child(DICT_ENTRY).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            let constant = (key.kind() == STRING_LIT && key.first_child().is_none()) || key.kind() == LITERAL;
            if constant {
                let text = cx.text_of(key).to_owned();
                cx.report(
                    key,
                    format!("every item is stored under the key `{text}`, so the dict keeps only the last"),
                )
                .emit();
            }
        }
    }
}

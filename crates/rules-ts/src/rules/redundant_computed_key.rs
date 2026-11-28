use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{COMPUTED_NAME, LITERAL, NUMBER, STRING};

use super::info;
use crate::syntax::string_value;

/// `{ ["name"]: value }` computes a key that is already written out: the brackets add
/// nothing to `{ "name": value }` but make the reader look for an expression.
///
/// Computed names that are a string or number literal are reported, in object literals
/// and classes. The names `constructor`, `prototype` and `__proto__` are left alone,
/// since writing them plainly changes their meaning: `"constructor"() {}` in a class is
/// the constructor, `["constructor"]() {}` a method. The fix, which is safe, removes the
/// brackets.
pub(crate) struct RedundantComputedKey(RuleInfo);

impl RedundantComputedKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-computed-key",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a computed property name is a literal written in brackets",
        ))
    }
}

impl Default for RedundantComputedKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantComputedKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPUTED_NAME])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for computed in cx.nodes_of(COMPUTED_NAME) {
            let mut children = computed.children();
            let (Some(literal), None) = (children.next(), children.next()) else { continue };
            if literal.kind() != LITERAL {
                continue;
            }
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING || t.kind() == NUMBER)
            else {
                continue;
            };
            if token.kind() == STRING
                && string_value(token.text())
                    .is_none_or(|v| matches!(v.as_str(), "constructor" | "prototype" | "__proto__"))
            {
                continue;
            }
            let text = String::from_utf8_lossy(token.text()).into_owned();
            cx.report(computed, format!("`[{text}]` computes a key that can be written as `{text}`"))
                .fix(Applicability::Safe, "remove the brackets", vec![replace(computed, text.clone())])
                .emit();
        }
    }
}

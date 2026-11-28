use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `"Hello, ${name}!"` is `"Hello, $name!"`. Braces are needed only when letters, digits or `_`
/// follow the name.
pub(crate) struct RedundantTemplateBraces(RuleInfo);

impl RedundantTemplateBraces {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-template-braces",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a string template puts a simple name in braces",
        ))
    }
}

impl Default for RedundantTemplateBraces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantTemplateBraces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(LONG_TEMPLATE) {
            let Some(name) = node.first_child() else { continue };
            if name.kind() != NAME_REF || text(name).starts_with('`') || node.children().count() != 1 {
                continue;
            }
            let Some(close) = node.last_token() else { continue };
            let follows = close.next_token().is_some_and(|t| {
                t.kind() == STRING_CONTENT
                    && t.text().first().is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 0x80)
            });
            if follows || close.kind() != TEMPLATE_END {
                continue;
            }
            let dollars = node.first_token().map_or(1, |t| t.text().len().saturating_sub(1));
            let replacement = format!("{}{}", "$".repeat(dollars), text(name));
            cx.report(node, format!("the braces around `{}` are not needed", text(name)))
                .fix(Applicability::Safe, "remove the braces", vec![tx0_rule::replace(node, replacement)])
                .emit();
        }
    }
}

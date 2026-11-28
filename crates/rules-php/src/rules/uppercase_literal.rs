use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_php::kind::{FALSE_KW, LITERAL, NULL_KW, TRUE_KW};
use tx0_rule::{Context, Rule, replace};

use super::info;

/// `TRUE`, `False`, `NULL`: PHP reads the constants in any case, and the common coding
/// standards write them in lowercase. The fix lowercases them.
pub(crate) struct UppercaseLiteral(RuleInfo);

impl UppercaseLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "uppercase-literal",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`true`, `false` or `null` is not written in lowercase",
        ))
    }
}

impl Rule for UppercaseLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(LITERAL)
            .filter(|l| {
                l.first_token().is_some_and(|t| {
                    matches!(t.kind(), TRUE_KW | FALSE_KW | NULL_KW)
                        && t.text().iter().any(u8::is_ascii_uppercase)
                })
            })
            .collect();
        for node in found {
            let text = String::from_utf8_lossy(node.text()).into_owned();
            let lower = text.to_ascii_lowercase();
            cx.report(node, format!("`{text}` is written in uppercase"))
                .fix(Applicability::Safe, format!("write `{lower}`"), vec![replace(node, lower.clone())])
                .emit();
        }
    }
}

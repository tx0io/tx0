use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{NO_SUBST_TEMPLATE, TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR};

use super::info;

/// A template literal without a substitution, as `` `ready` ``, promises interpolation
/// that never comes; quotes say plainly that the text is fixed.
///
/// Reported are untagged templates without `${...}` that fit on one line and contain no
/// quote characters, which would need escaping in a string. Templates in tagged calls,
/// where the tag reads them, are left alone. The fix, which is safe, writes a string with
/// double quotes.
pub(crate) struct BacktickStringWithoutPlaceholder(RuleInfo);

impl BacktickStringWithoutPlaceholder {
    pub(crate) fn new() -> Self {
        Self(info(
            "backtick-string-without-placeholder",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a template literal has no substitution, so a string would do",
        ))
    }
}

impl Default for BacktickStringWithoutPlaceholder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BacktickStringWithoutPlaceholder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TEMPLATE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for template in cx.nodes_of(TEMPLATE_EXPR) {
            if template.parent().is_some_and(|p| p.kind() == TAGGED_TEMPLATE_EXPR) {
                continue;
            }
            let Some(token) = template.first_token().filter(|t| t.kind() == NO_SUBST_TEMPLATE) else {
                continue;
            };
            let text = String::from_utf8_lossy(token.text());
            // An unterminated template, at the end of a file cut off, has no closing backtick.
            let Some(body) = text.strip_prefix('`').and_then(|t| t.strip_suffix('`')) else { continue };
            if body.contains(['\n', '\r', '"', '\'', '\\']) {
                continue;
            }
            cx.report(template, "this template literal has no substitution; a string would do")
                .fix(Applicability::Safe, "write a string", vec![replace(template, format!("\"{body}\""))])
                .emit();
        }
    }
}

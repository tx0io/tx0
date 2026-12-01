use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{INT, LITERAL};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;

/// `0755` is octal because of its leading zero, which is easy to miss and easy to add by
/// accident, as in `0100` for a hundred. Since Go 1.13 the prefix `0o`, as in `0o755`,
/// says it explicitly.
///
/// Integer literals of more than one digit that start with `0` followed by a digit are
/// reported. The fix inserts the `o` and is safe, since the value stays the same.
pub(crate) struct LegacyOctalLiteral(RuleInfo);

impl LegacyOctalLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-octal-literal",
            Tier::All,
            Level::Warning,
            &["style"],
            "an octal number is written with a leading `0` instead of the `0o` prefix",
        ))
    }
}

impl Default for LegacyOctalLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyOctalLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The `0o` prefix came with Go 1.13.
        if !crate::version::at_least(cx, 13) {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT) else { continue };
            let text = token.text();
            let legacy = text.len() > 1
                && text[0] == b'0'
                && text[1..].iter().all(|b| b.is_ascii_digit() || *b == b'_')
                && text[1].is_ascii_digit();
            if !legacy {
                continue;
            }
            let digits = String::from_utf8_lossy(&text[1..]).into_owned();
            cx.report(literal, format!("this octal number reads better as `0o{digits}`"))
                .fix(
                    Applicability::Safe,
                    "write the `0o` prefix",
                    vec![replace(literal, format!("0o{digits}"))],
                )
                .emit();
        }
    }
}

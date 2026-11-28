use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{LITERAL, NUMBER};

use super::info;

/// `017` is fifteen, not seventeen: a number literal with a leading zero and only octal
/// digits is read as octal in sloppy scripts, and is a syntax error in strict code and
/// modules. `0o17` says octal explicitly, and `17` says decimal.
///
/// Reported are number literals that start with `0` followed by another digit, such as
/// `017` or `08`. For those made of octal digits only the fix, which is safe, writes the
/// same value as `0o17`; `08` and `09` are decimal despite the zero and have no fix.
pub(crate) struct LegacyOctalNumber(RuleInfo);

impl LegacyOctalNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-octal-number",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a number literal starts with `0` and another digit, which reads as octal",
        ))
    }
}

impl Default for LegacyOctalNumber {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyOctalNumber {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == NUMBER) else { continue };
            let text = token.text();
            if text.len() < 2 || text[0] != b'0' || !text[1].is_ascii_digit() {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            if text.iter().all(|b| (b'0'..=b'7').contains(b) || *b == b'_') {
                let fixed = format!("0o{}", shown.trim_start_matches('0').trim_start_matches('_'));
                let fixed = if fixed == "0o" { "0".to_owned() } else { fixed };
                cx.report(literal, format!("`{shown}` is read as octal; write `{fixed}` to say so"))
                    .fix(
                        Applicability::Safe,
                        format!("write `{fixed}`"),
                        vec![replace(literal, fixed.clone())],
                    )
                    .emit();
            } else {
                cx.report(literal, format!("`{shown}` is decimal despite its leading zero")).emit();
            }
        }
    }
}

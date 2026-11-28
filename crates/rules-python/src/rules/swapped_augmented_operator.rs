use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{ASSIGN_STMT, EQ, MINUS, PLUS, TILDE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `total =+ price`: this assigns `+price` to `total`, where `total += price` was almost
/// certainly meant. The spacing gives it away: the sign sits against the `=`, away from
/// its operand.
///
/// Reported are `=+`, `=-` and `=~` written with a space before the `=` and after the
/// sign, and none between them.
pub(crate) struct SwappedAugmentedOperator(RuleInfo);

impl SwappedAugmentedOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-augmented-operator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`=+`, `=-` or `=~` is written where an augmented assignment was likely meant",
        ))
    }
}

impl Default for SwappedAugmentedOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedAugmentedOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            for eq in stmt.child_tokens().filter(|t| t.kind() == EQ) {
                let Some(sign) = eq.next_token() else { continue };
                if ![PLUS, MINUS, TILDE].contains(&sign.kind()) {
                    continue;
                }
                let (eq_range, sign_range) = (eq.text_range(), sign.text_range());
                let before = eq_range.start.checked_sub(1).and_then(|i| text.get(i as usize));
                let after = text.get(sign_range.end as usize);
                let spaced = before.is_some_and(u8::is_ascii_whitespace) && after.is_some_and(|b| *b == b' ');
                if eq_range.end != sign_range.start || !spaced {
                    continue;
                }
                let op = String::from_utf8_lossy(sign.text()).into_owned();
                let message = if op == "~" {
                    "`=~` assigns the inverted value; the spacing suggests something else was meant"
                        .to_owned()
                } else {
                    format!("`={op}` assigns `{op}value`; `{op}=` was likely meant")
                };
                cx.report_span(Span::new(eq_range.start, sign_range.end), crate::symbol(stmt), message)
                    .emit();
            }
        }
    }
}

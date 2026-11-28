use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::a11y::AriaType;
use super::{a11y, info};

/// Each ARIA state and property takes values of one kind: `true` or `false`, a number, or
/// one of a few tokens. Browsers treat other values as if the attribute were missing or
/// use a default, so `aria-hidden="yes"` hides nothing.
///
/// Reported are literal values of the states and properties of WAI-ARIA 1.2 that do not fit
/// their kind. Token values are compared without regard to case.
pub(crate) struct AriaValueMismatch(RuleInfo);

impl AriaValueMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "aria-value-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an ARIA state or property is given a value it does not accept",
        ))
    }
}

impl Default for AriaValueMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AriaValueMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            for attr in tag.attributes() {
                let Some(name) = crate::jsx::attribute_name(*attr) else { continue };
                let Some(kind) = a11y::aria_type(&name) else { continue };
                let Some(value) = a11y::value(*attr).text() else { continue };
                let lower = value.trim().to_ascii_lowercase();
                let fits = match kind {
                    AriaType::Boolean => matches!(lower.as_str(), "true" | "false"),
                    AriaType::OptionalBoolean => matches!(lower.as_str(), "true" | "false" | "undefined"),
                    AriaType::Tristate => matches!(lower.as_str(), "true" | "false" | "mixed"),
                    AriaType::Integer => lower.parse::<i64>().is_ok(),
                    AriaType::Number => lower.parse::<f64>().is_ok(),
                    AriaType::Token(tokens) => tokens.contains(&lower.as_str()),
                    AriaType::Tokens(tokens) => {
                        lower.split_ascii_whitespace().all(|t| tokens.contains(&t)) && !lower.is_empty()
                    }
                    AriaType::Text => true,
                };
                if !fits {
                    cx.report(*attr, format!("`{name}` does not accept the value \"{value}\"")).emit();
                }
            }
        }
    }
}

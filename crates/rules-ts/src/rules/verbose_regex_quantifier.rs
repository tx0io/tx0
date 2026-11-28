use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::patterns;

/// `*`, `+`, `?` and `\d` are the usual short forms of `{0,}`, `{1,}`, `{0,1}` and `[0-9]`.
/// The long forms make the pattern longer to read without changing what it matches.
///
/// Reported are literal patterns that contain one of these long forms outside escapes.
pub(crate) struct VerboseRegexQuantifier(RuleInfo);

impl VerboseRegexQuantifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "verbose-regex-quantifier",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a pattern writes a quantifier or class the long way, as `{0,}`, `{1,}`, `{0,1}` or `[0-9]`",
        ))
    }
}

impl Default for VerboseRegexQuantifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VerboseRegexQuantifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            if !found.literal {
                continue;
            }
            let text = &found.text;
            let long = ["{0,}", "{1,}", "{0,1}", "[0-9]"].into_iter().find(|f| {
                text.match_indices(f)
                    .any(|(i, _)| text[..i].chars().rev().take_while(|c| *c == '\\').count() % 2 == 0)
            });
            if let Some(form) = long {
                let short = match form {
                    "{0,}" => "*",
                    "{1,}" => "+",
                    "{0,1}" => "?",
                    _ => "\\d",
                };
                cx.report(cx.tree().node(found.node), format!("`{form}` is written `{short}`")).emit();
            }
        }
    }
}

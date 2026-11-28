use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{FLOAT_LITERAL, LITERAL};

/// `3.14159` and `2.718` are approximations of π and e that are less precise than the
/// `double` constants `Math.PI` and `Math.E`, and the error grows in every computation that
/// uses them.
///
/// Reported is a floating-point literal of at least three decimal places that agrees with
/// π or e up to its last digit but is not the full constant.
pub(crate) struct ApproximateMathConstant(RuleInfo);

impl ApproximateMathConstant {
    pub(crate) fn new() -> Self {
        Self(info(
            "approximate-math-constant",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "pi or e is written as a literal approximation instead of Math.PI or Math.E",
        ))
    }
}

impl Default for ApproximateMathConstant {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ApproximateMathConstant {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == FLOAT_LITERAL) else { continue };
            let text =
                String::from_utf8_lossy(token.text()).trim_end_matches(['d', 'D', 'f', 'F']).to_owned();
            let Some((whole, fraction)) = text.split_once('.') else { continue };
            if fraction.len() < 3 || fraction.contains(['e', 'E']) {
                continue;
            }
            for (name, digits) in
                [("Math.PI", "3.14159265358979323846"), ("Math.E", "2.71828182845904523536")]
            {
                let (w, f) = digits.split_once('.').unwrap_or(("", ""));
                if whole == w && f.starts_with(fraction) && fraction.len() < 15 {
                    found.push((literal, format!("`{text}` approximates `{name}`, which is more precise")));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

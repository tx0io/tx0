use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{FLOAT_LITERAL, INT_LITERAL, LITERAL};

use super::support::calls_named;
use crate::syntax::unparen;

/// Frame rates above 60 per second cost power on every frame drawn. They help animations
/// and games, but a fixed request for them keeps the cost even when nothing moves.
///
/// Reported is `setFrameRate` whose first argument is a number literal above 60.
pub(crate) struct HighFrameRate(RuleInfo);

impl HighFrameRate {
    pub(crate) fn new() -> Self {
        Self(info(
            "frame-rate-above-sixty",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a surface asks for a frame rate above 60, which makes the display and the GPU work harder for every frame",
        ))
    }
}

impl Default for HighFrameRate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HighFrameRate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setFrameRate"]) {
            let Some(first) = call.arguments().next().map(unparen).filter(|a| a.kind() == LITERAL) else {
                continue;
            };
            let Some(token) =
                first.first_token().filter(|t| t.kind() == INT_LITERAL || t.kind() == FLOAT_LITERAL)
            else {
                continue;
            };
            let digits: String = String::from_utf8_lossy(token.text())
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if digits.parse::<f64>().is_ok_and(|v| v > 60.0) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "a frame rate above 60 costs power on every frame").emit();
        }
    }
}

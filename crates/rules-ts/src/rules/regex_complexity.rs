use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};
use crate::regex::{Kind, parse, patterns, walk};

/// Long patterns are hard to read and to change safely, and their behaviour on unusual
/// input is hard to predict. Splitting them, naming the parts or matching in several steps
/// keeps each one understandable.
///
/// The complexity of a pattern is the number of its groups, alternatives beyond the first,
/// character classes, quantifiers and back references. The limit is the parameter `max`
/// (20 by default).
pub(crate) struct RegexComplexity(RuleInfo);

impl RegexComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "regex-complexity",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a regular expression has more groups, alternatives, classes and quantifiers than the configured maximum",
        );
        info.params =
            vec![super::shape::integer_param("max", 20, "the highest complexity a pattern may have")];
        Self(info)
    }
}

impl Default for RegexComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let mut score = parsed.len().saturating_sub(1);
            for node in &nodes {
                score += match &node.kind {
                    Kind::Group { body, .. } => 1 + body.len().saturating_sub(1),
                    Kind::Class { .. } | Kind::Quantified { .. } => 1,
                    Kind::Escape(e) if e.starts_with(|c: char| c.is_ascii_digit()) || e.starts_with('k') => 1,
                    _ => 0,
                };
            }
            if score > max {
                cx.report(
                    cx.tree().node(found.node),
                    format!("this pattern has a complexity of {score}, more than {max}"),
                )
                .emit();
            }
        }
    }
}

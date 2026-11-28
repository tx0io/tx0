use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};

use crate::syntax::{in_loop, is_string_literal, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// Constructing a `Regex` parses the pattern and builds a matcher, which costs far more than
/// a match. Created inside a loop with the same pattern, that work repeats each round; a
/// static field, or the static `Regex` methods that cache patterns, do it once.
pub(crate) struct RegexBuiltInLoop(RuleInfo);

impl RegexBuiltInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-built-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a `Regex` is created inside a loop, so its pattern is parsed again on every round",
        ))
    }
}

impl Default for RegexBuiltInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexBuiltInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Regex"]) {
            return;
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            if !type_child(new).map(type_text).is_some_and(|t| t == "Regex" || t.ends_with(".Regex"))
                || !in_loop(new)
            {
                continue;
            }
            let pattern = new
                .child(tx0_csharp::kind::ARG_LIST)
                .and_then(|a| a.children().next())
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if pattern.is_some_and(|p| is_string_literal(unparen(p))) {
                cx.report(new, "the same regular expression is built on every round of the loop")
                    .note("keep it in a static field")
                    .emit();
            }
        }
    }
}

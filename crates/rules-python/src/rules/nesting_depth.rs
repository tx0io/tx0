use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::limited;
use crate::metrics::{Functions, name_of};

/// Code nested deep in `if`, `for`, `while`, `try`, `with` and `match` statements is hard
/// to follow, since every level adds a condition to keep in mind. The depth counts those
/// statements around a statement within one function; `elif` and `else` do not add a
/// level, and nested functions start again at zero. The finding is on the first statement
/// that goes past the limit.
///
/// The limit is the parameter `max`, 5 by default.
pub(crate) struct NestingDepth(RuleInfo);

impl NestingDepth {
    pub(crate) fn new() -> Self {
        Self(limited(
            "nesting-depth",
            Tier::Recommended,
            "control statements are nested deeper than the limit",
            "max",
            5,
            "the deepest nesting of control statements in a function",
        ))
    }
}

impl Default for NestingDepth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestingDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let functions = Functions::of(cx);
        for facts in functions.iter() {
            let Some(&(node, depth)) = facts.deep.iter().find(|(_, d)| *d > limit) else { continue };
            let (def, node) = (cx.tree().node(facts.def), cx.tree().node(node));
            let name = name_of(def);
            let keyword =
                node.first_token().map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            let range =
                node.first_token().map_or_else(|| node.text_range(), tx0_syntax::SyntaxToken::text_range);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(node),
                format!(
                    "this `{keyword}` in `{name}` is nested {depth} levels deep, past the limit of {limit}"
                ),
            )
            .note("return early, or move the inner part into a function")
            .emit();
        }
    }
}

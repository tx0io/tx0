use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::*;

use super::info;
use crate::syntax::item_name;

/// A long function does many things, and each has to be understood together with the rest.
/// Splitting it into functions with names says what the parts do. The lines of the body
/// count, from its `{` to its `}`, blank lines and comments included, since they are lines
/// to read. The maximum is the parameter `max_lines`, 100 by default.
pub(crate) struct LongFunction(RuleInfo);

impl LongFunction {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-function",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function has more lines than the configured maximum",
        );
        info.params = vec![Param::new(
            "max_lines",
            ParamValue::Integer(100),
            "the most lines a function body may have",
        )];
        Self(info)
    }
}

impl Default for LongFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FN) {
            let Some(body) = function.child(BLOCK) else { continue };
            let range = body.text_range();
            let Some(text) = cx.text().get(range.start as usize..range.end as usize) else { continue };
            let lines = text.lines().count();
            if lines > max {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    format!("`{name}` has {lines} lines, more than {max}"),
                )
                .note("split it into functions that each do one thing")
                .emit();
            }
        }
    }
}

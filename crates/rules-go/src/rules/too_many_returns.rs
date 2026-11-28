use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::enclosing_function;

/// Early returns keep code flat, but a function with many exits is hard to reason about as
/// a whole: every exit must leave things in a consistent state, and a change to what the
/// function returns must be made at each one. Many returns often mean that the function
/// decides several unrelated things.
///
/// The `return` statements of the function itself are counted, not those of function
/// literals inside it. The maximum is the parameter `max_returns`, 8 by default.
pub(crate) struct TooManyReturns(RuleInfo);

impl TooManyReturns {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "too-many-returns",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function has more `return` statements than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_returns".to_owned(),
            default: ParamValue::Integer(8),
            description: "the most `return` statements a function may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for TooManyReturns {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyReturns {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_returns")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(body) = function.child(BLOCK) else { continue };
            let returns = body
                .descendants()
                .filter(|n| n.kind() == RETURN_STMT && enclosing_function(*n) == Some(function))
                .count();
            if returns <= max {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(function),
                format!("`{shown}` has {returns} `return` statements, more than {max}"),
            )
            .emit();
        }
    }
}

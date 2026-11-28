use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, LITERAL, RETURN_STMT, STRING_LIT};
use tx0_rule::{Context, Rule};

use crate::api::{Keyword, keyword_constant};
use crate::defs::own_nodes;
use crate::metrics::name_span;
use crate::syntax::same_tokens;

use super::info;

/// A function with several `return` statements that all hand back the same constant computes
/// nothing for its caller; either the paths were meant to return different values, or the
/// result can go. `None` is left alone, as are functions with a single `return`.
pub(crate) struct SameLiteralEveryReturn(RuleInfo);

impl SameLiteralEveryReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "same-literal-every-return",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "every `return` of a function gives the same literal, so the result tells the caller nothing",
        ))
    }
}

impl Default for SameLiteralEveryReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SameLiteralEveryReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            let returns: Vec<_> = own_nodes(def).filter(|n| n.kind() == RETURN_STMT).collect();
            if returns.len() < 3 {
                continue;
            }
            let values: Vec<_> = returns.iter().filter_map(|r| r.first_child()).collect();
            if values.len() != returns.len() {
                continue;
            }
            let first = values[0];
            let constant = (first.kind() == LITERAL || first.kind() == STRING_LIT)
                && keyword_constant(first) != Some(Keyword::None);
            if constant && values.iter().all(|v| same_tokens(*v, first)) {
                cx.report_span(
                    name_span(def),
                    crate::symbol(def),
                    "every `return` of this function gives the same value",
                )
                .emit();
            }
        }
    }
}

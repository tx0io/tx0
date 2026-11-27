use tx0_config::{RuleInfo, Tier};
use tx0_python::kind::RETURN_STMT;
use tx0_rule::{Context, Rule};

use super::limited;
use crate::metrics::{Functions, name_of, name_span};

/// A function that returns from many places is hard to follow, since every `return` is
/// another way out to keep in mind when changing it. Counted are the `return` statements
/// of the function's own body, not those of nested functions.
///
/// The limit is the parameter `max`, 6 by default.
pub(crate) struct TooManyReturns(RuleInfo);

impl TooManyReturns {
    pub(crate) fn new() -> Self {
        Self(limited(
            "too-many-returns",
            Tier::Strict,
            "a function has more `return` statements than the limit",
            "max",
            6,
            "the most `return` statements a function may have",
        ))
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

    fn check(&self, cx: &mut Context<'_>) {
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        if cx.nodes_of(RETURN_STMT).len() <= limit {
            return;
        }
        let functions = Functions::of(cx);
        for facts in functions.iter().filter(|f| f.returns > limit) {
            let (def, count) = (cx.tree().node(facts.def), facts.returns);
            let name = name_of(def);
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{name}` has {count} `return` statements, more than the limit of {limit}"),
            )
            .emit();
        }
    }
}

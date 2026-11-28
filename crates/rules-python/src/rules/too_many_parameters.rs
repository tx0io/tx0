use tx0_config::{RuleInfo, Tier};
use tx0_python::kind::FUNCTION_DEF;
use tx0_rule::{Context, Rule, Triggers};

use super::limited;
use crate::defs::{Params, class_of, decorated_with};
use crate::metrics::{name_of, name_span};

/// A function that takes many parameters is hard to call correctly and usually does
/// several things. Counted are all named parameters, positional and keyword-only, but not
/// `*args` and `**kwargs`, and not the first parameter of a method, which receives the
/// instance or class. Functions marked `@overload` or `@override` are left alone, since
/// their signature is decided elsewhere.
///
/// The limit is the parameter `max`, 7 by default.
pub(crate) struct TooManyParameters(RuleInfo);

impl TooManyParameters {
    pub(crate) fn new() -> Self {
        Self(limited(
            "too-many-parameters",
            Tier::Strict,
            "a function takes more parameters than the limit",
            "max",
            7,
            "the most named parameters a function may take",
        ))
    }
}

impl Default for TooManyParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(params) = Params::of(def) else { continue };
            let mut count = params.positional.len() + params.keyword_only.len();
            if count <= limit || decorated_with(def, &["overload", "override"]) {
                continue;
            }
            if class_of(def).is_some()
                && !decorated_with(def, &["staticmethod"])
                && !params.positional.is_empty()
            {
                count -= 1;
            }
            if count <= limit {
                continue;
            }
            let name = name_of(def);
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{name}` takes {count} parameters, more than the limit of {limit}"),
            )
            .note("group related parameters in an object, or split the function")
            .emit();
        }
    }
}

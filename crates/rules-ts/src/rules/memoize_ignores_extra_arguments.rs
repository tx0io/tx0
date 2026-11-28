use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, PARAM, PARAM_LIST};

use super::info;
use crate::syntax::{arguments, callee, unparen};

/// `_.memoize(fn)` caches results by the first argument alone. A function of several
/// parameters then returns the result of an earlier call that had the same first argument
/// and different others. A resolver as second argument builds a key from all of them.
///
/// Reported are `memoize` calls through `_`, `lodash` or `underscore`, or imported from
/// them, with a single argument that is a function of two or more parameters.
pub(crate) struct MemoizeIgnoresExtraArguments(RuleInfo);

impl MemoizeIgnoresExtraArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "memoize-ignores-extra-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function with several parameters is memoized by Lodash or Underscore without a resolver, so only the first argument is the cache key",
        ))
    }
}

impl Default for MemoizeIgnoresExtraArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemoizeIgnoresExtraArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("memoize") || !(text.contains("lodash") || text.contains("underscore")) {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call) else { continue };
            if !matches!(target.text(), b"memoize" | b"_.memoize" | b"lodash.memoize") {
                continue;
            }
            let args = arguments(call);
            let [function] = args.as_slice() else { continue };
            let function = unparen(*function);
            if !super::react::is_plain_function(function) {
                continue;
            }
            let params =
                function.child(PARAM_LIST).map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count());
            if params >= 2 {
                cx.report(call, format!("this caches by the first of {params} arguments only")).emit();
            }
        }
    }
}

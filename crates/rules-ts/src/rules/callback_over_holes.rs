use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, callee, member, recovered, unparen};

/// `new Array(5).map((_, i) => i)`: `Array(n)` makes an array of `n` holes, and `map`,
/// `forEach`, `filter` and the other callback methods skip holes, so the callback never
/// runs and the result is again five holes. `Array.from({ length: 5 }, (_, i) => i)` or
/// `new Array(5).fill(0).map(...)` do what was meant.
///
/// `Array` must be the global one, called with a single argument that is not an array or
/// string literal.
pub(crate) struct CallbackOverHoles(RuleInfo);

impl CallbackOverHoles {
    pub(crate) fn new() -> Self {
        Self(info(
            "callback-over-holes",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an array method's callback is never run on the empty slots of `Array(n)`",
        ))
    }
}

impl Default for CallbackOverHoles {
    fn default() -> Self {
        Self::new()
    }
}

const SKIPPING: [&str; 8] = ["every", "filter", "flatMap", "forEach", "map", "reduce", "reduceRight", "some"];

impl Rule for CallbackOverHoles {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method)) = call.first_child().and_then(member) else { continue };
            if !SKIPPING.contains(&method) {
                continue;
            }
            let array = unparen(object);
            if array.kind() != NEW_EXPR && array.kind() != CALL_EXPR {
                continue;
            }
            let args = arguments(array);
            let [size] = args.as_slice() else { continue };
            let size = unparen(*size);
            if crate::syntax::string_constant(size).is_some()
                || [tx0_ts::kind::ARRAY_EXPR, tx0_ts::kind::SPREAD_ELEMENT].contains(&size.kind())
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if callee(array).and_then(|c| scopes.global(c)) != Some("Array") || recovered(call) {
                continue;
            }
            cx.report(
                call,
                format!(
                    "`{method}` skips the empty slots that `Array(n)` creates, so its callback never runs"
                ),
            )
            .note("fill the array first, or use `Array.from({ length: n }, ...)`")
            .emit();
        }
    }
}

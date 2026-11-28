use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR, SPREAD_ELEMENT, TYPE_ARGS};

use super::{calls, info};
use crate::scope::Scopes;

/// `Array(a, b)` and `new Array(a, b)` build the array `[a, b]`, but `Array(3)` builds an
/// empty array of length three: the same call means two different things depending on
/// the number of arguments. A literal says which is meant.
///
/// Reported are calls of the global `Array`, with or without `new`, with no argument or
/// with two or more. A single argument, which sets the length, is left alone, and so is
/// a call with a spread argument, whose number of arguments is not known. The fix
/// writes the literal; it is safe without type arguments and unsafe with them, as
/// `new Array<T>()` gives the element type that `[]` would leave to inference.
pub(crate) struct ArrayLiteralCandidate(RuleInfo);

impl ArrayLiteralCandidate {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-literal-candidate",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array is built by calling `Array` where a literal says the same",
        ))
    }
}

impl Default for ArrayLiteralCandidate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayLiteralCandidate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["Array"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["Array"]) {
            if call.kind() != CALL_EXPR && call.kind() != NEW_EXPR {
                continue;
            }
            let Some(callee) = calls::callee(call) else { continue };
            if scopes.global(callee) != Some("Array") {
                continue;
            }
            let args = calls::args(call);
            // With a spread, the number of arguments is not known.
            if args.len() == 1 || args.iter().any(|a| a.kind() == SPREAD_ELEMENT) {
                continue;
            }
            let items: Vec<&str> = args.iter().map(|a| cx.text_of(*a)).collect();
            let literal = format!("[{}]", items.join(", "));
            let applicability =
                if call.child(TYPE_ARGS).is_some() { Applicability::Unsafe } else { Applicability::Safe };
            cx.report(call, "this call builds an array that a literal writes more plainly")
                .fix(applicability, "write an array literal", vec![replace(call, literal)])
                .emit();
        }
    }
}

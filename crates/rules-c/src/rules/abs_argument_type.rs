use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::types::{Base, int_width, type_of};

/// `abs(offset)` with `long offset`, or `abs(x)` with `double x`: `abs` takes and returns
/// an `int`, so a wider value is truncated before its sign is dropped and a floating value
/// loses its fraction. `labs`, `llabs` and `fabs` take those types.
///
/// The argument must be a variable whose declaration in the file gives its type, and the
/// file must include `<stdlib.h>`, so that `abs` is the C library's function and not a
/// type-generic macro of the project's own, as the Linux kernel has.
pub(crate) struct AbsArgumentType(RuleInfo);

impl AbsArgumentType {
    pub(crate) fn new() -> Self {
        Self(info(
            "abs-argument-type",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-681"],
            "`abs` is given a value wider than `int` or a floating value, which it truncates",
        ))
    }
}

impl Default for AbsArgumentType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbsArgumentType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["abs"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        // The Linux kernel and others define a type-generic `abs` of their own in headers.
        if !library_function(&scopes, b"abs") || !super::parts::includes(cx, b"stdlib.h") {
            return;
        }
        for call in Calls::named(cx, &[b"abs"]) {
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let Some(decl) = scopes.decl_of(*arg) else { continue };
            let message = if int_width(&decl).is_some_and(|w| w.long) {
                "`abs` takes an `int`, so this wider value is truncated first; `labs` or `llabs` takes it whole"
            } else if crate::types::decl_type(&scopes, &decl)
                .is_some_and(|t| t.derived.is_empty() && t.base == Base::Floating)
                && type_of(&scopes, *arg).is_some()
            {
                "`abs` takes an `int`, so this floating value loses its fraction; `fabs` keeps it"
            } else {
                continue;
            };
            if !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.node, message).emit();
        }
    }
}

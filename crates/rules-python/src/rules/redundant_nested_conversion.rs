use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{Args, builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `sorted` already returns a new list, so `list(sorted(x))` copies it again; `set(list(x))`,
/// `tuple(list(x))` and `sorted(list(x))` make an intermediate collection that the outer call
/// throws away. Calling the outer function on `x` directly does the same work once.
pub(crate) struct RedundantNestedConversion(RuleInfo);

impl RedundantNestedConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-nested-conversion",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a collection is converted twice in a row, as in `list(sorted(x))` or `set(list(x))`, where the outer call alone gives the result",
        ))
    }
}

impl Default for RedundantNestedConversion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantNestedConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let outer = crate::api::callee_last(call);
            if !matches!(outer, Some(b"list" | b"set" | b"tuple" | b"sorted")) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let Some(inner) = args.positional.first().map(|a| unparen(*a)).filter(|a| a.kind() == CALL_EXPR)
            else {
                continue;
            };
            if args.positional.len() != 1 || args.unpacked {
                continue;
            }
            let Some(arg) = only_argument(inner) else { continue };
            let _ = arg;
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let (Some(outer), Some(inner_name)) =
                (builtin_callee(scopes, call), builtin_callee(scopes, inner))
            else {
                continue;
            };
            let redundant = match outer {
                "list" => matches!(inner_name, "list" | "sorted" | "tuple"),
                "tuple" => matches!(inner_name, "tuple" | "list"),
                "set" => matches!(inner_name, "set" | "list" | "tuple"),
                "sorted" => {
                    matches!(inner_name, "list" | "tuple") && args.keywords.is_empty()
                        || inner_name == "sorted" && args.keywords.is_empty()
                }
                _ => false,
            };
            if redundant {
                cx.report(
                    call,
                    format!("`{inner_name}` inside `{outer}` makes a collection that is thrown away"),
                )
                .emit();
            }
        }
    }
}

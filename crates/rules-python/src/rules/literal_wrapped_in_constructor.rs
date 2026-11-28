use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    CALL_EXPR, DICT_COMP, DICT_EXPR, LIST_COMP, LIST_EXPR, SET_COMP, SET_EXPR, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `list([1, 2])`, `set([x for x in xs])` and `dict({"a": 1})` build a collection only to copy it
/// into another. A display or comprehension of the wanted kind, such as `[1, 2]`, `{x for x in
/// xs}` or `{"a": 1}`, builds it once.
pub(crate) struct LiteralWrappedInConstructor(RuleInfo);

impl LiteralWrappedInConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-wrapped-in-constructor",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a list, set, tuple or dict display or comprehension is passed to the constructor of a collection that the display could write directly",
        ))
    }
}

impl Default for LiteralWrappedInConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralWrappedInConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(crate::api::callee_last(call), Some(b"list" | b"set" | b"tuple" | b"dict")) {
                continue;
            }
            let Some(arg) = only_argument(call).map(unparen) else { continue };
            let kind = arg.kind();
            if ![LIST_EXPR, LIST_COMP, SET_EXPR, SET_COMP, DICT_EXPR, DICT_COMP, TUPLE_EXPR].contains(&kind) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = builtin_callee(scopes, call) else { continue };
            let wasteful = match name {
                "list" => kind == LIST_EXPR || kind == LIST_COMP || kind == TUPLE_EXPR,
                "set" => [LIST_EXPR, LIST_COMP, SET_EXPR, SET_COMP, TUPLE_EXPR].contains(&kind),
                "tuple" => kind == TUPLE_EXPR || kind == LIST_EXPR,
                "dict" => kind == DICT_EXPR || kind == DICT_COMP,
                _ => false,
            };
            if wasteful {
                cx.report(
                    call,
                    format!("`{name}(...)` copies a collection that a display could build directly"),
                )
                .emit();
            }
        }
    }
}

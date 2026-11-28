use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, TYPE_ARGS};

use super::{info, vue};
use crate::syntax::{Constant, arguments, callee, constant, unparen};

/// `ref()` and `ref(null)` infer the type `undefined` or `null`, so assigning the real
/// value later fails to type-check or forces a cast. `ref<User | null>(null)` states what
/// the ref will hold.
///
/// Reported, in TypeScript files, are calls of `ref` and `shallowRef` without type
/// arguments whose argument is missing, `null`, `undefined` or an empty array.
pub(crate) struct RefWithoutType(RuleInfo);

impl RefWithoutType {
    pub(crate) fn new() -> Self {
        Self(info(
            "ref-without-type",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a Vue `ref` is created without a type and without a value that gives one",
        ))
    }
}

impl Default for RefWithoutType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RefWithoutType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        let javascript = [".js", ".jsx", ".mjs", ".cjs"].iter().any(|e| path.ends_with(e));
        if javascript || !vue::uses_vue(cx) {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !callee(call).is_some_and(|c| matches!(c.text(), b"ref" | b"shallowRef"))
                || call.child(TYPE_ARGS).is_some()
            {
                continue;
            }
            let args = arguments(call);
            let untyped = match args.first().map(|a| unparen(*a)) {
                None => true,
                Some(a) => {
                    constant(a) == Some(Constant::Null)
                        || a.text() == b"undefined"
                        || (a.kind() == tx0_ts::kind::ARRAY_EXPR && a.children().next().is_none())
                }
            };
            if untyped
                && call.parent().is_some_and(|p| p.kind() == tx0_ts::kind::DECLARATOR)
                && call.parent().and_then(|d| d.child(tx0_ts::kind::TYPE_ANNOTATION)).is_none()
            {
                cx.report(call, "this ref has no type for the value it will hold").emit();
            }
        }
    }
}

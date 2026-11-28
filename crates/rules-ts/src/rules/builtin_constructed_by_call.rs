use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::scope::Scopes;
use crate::syntax::callee;

/// `Map`, `Set`, `WeakMap`, `WeakSet`, `WeakRef`, `Promise`, `Proxy`, `ArrayBuffer`,
/// `DataView` and the typed arrays can only be constructed: calling them without `new`
/// throws a `TypeError`.
///
/// Reported are calls of these globals without `new`, when the file does not declare a name
/// of the same spelling.
pub(crate) struct BuiltinConstructedByCall(RuleInfo);

impl BuiltinConstructedByCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "builtin-constructed-by-call",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a built-in constructor such as `Map`, `Set` or `Promise` is called without `new`, which throws",
        ))
    }
}

impl Default for BuiltinConstructedByCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BuiltinConstructedByCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CONSTRUCTORS: &[&str] = &[
            "Map",
            "Set",
            "WeakMap",
            "WeakSet",
            "WeakRef",
            "Promise",
            "Proxy",
            "ArrayBuffer",
            "SharedArrayBuffer",
            "DataView",
            "Int8Array",
            "Uint8Array",
            "Uint8ClampedArray",
            "Int16Array",
            "Uint16Array",
            "Int32Array",
            "Uint32Array",
            "Float32Array",
            "Float64Array",
            "BigInt64Array",
            "BigUint64Array",
            "FinalizationRegistry",
        ];
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call).filter(|c| c.kind() == tx0_ts::kind::NAME_REF) else { continue };
            let text = crate::syntax::token_str(target.first_token().expect("a name has a token"));
            if !CONSTRUCTORS.contains(&text) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.global(target).is_some() {
                cx.report(call, format!("`{text}` can only be constructed with `new`; this call throws"))
                    .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{keyword, only_argument};
use crate::scope::Scopes;

use super::info;

/// Modes such as CBC, CTR and GCM need a fresh, unpredictable IV or nonce for every message.
/// With a fixed one, equal messages encrypt to equal ciphertexts, and in CTR and GCM two
/// messages under the same key and nonce reveal each other. Reported are string and bytes
/// literals given as `iv` or `nonce` to `AES.new` and the other ciphers of `PyCryptodome`,
/// and as the argument of the `modes` of `cryptography`, such as `modes.CBC(b"...")`.
pub(crate) struct ConstantIv(RuleInfo);

impl ConstantIv {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-iv",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "data is encrypted with an initialization vector or nonce written in the source",
        ))
    }
}

impl Default for ConstantIv {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantIv {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            // The last token, not the text after the last dot: searching the text of a long chain
            // of calls for a dot from every call would take time in the square of its length.
            let last = callee.last_token().map_or(&b""[..], tx0_syntax::SyntaxToken::text);
            if !matches!(last, b"new" | b"CBC" | b"CTR" | b"GCM" | b"OFB" | b"CFB" | b"CFB8") {
                continue;
            }
            let literal_kw = [&b"iv"[..], b"nonce", b"initialization_vector"]
                .iter()
                .find_map(|k| keyword(call, k))
                .filter(|v| v.kind() == STRING_LIT);
            if let Some(value) = literal_kw
                && call.first_child().is_some_and(|c| c.text().ends_with(b".new"))
            {
                cx.report(value, "this IV or nonce is written in the source, so every message reuses it")
                    .emit();
                continue;
            }
            let Some(arg) = only_argument(call).filter(|a| a.kind() == STRING_LIT) else { continue };
            if call.first_child().is_none_or(|c| {
                !matches!(
                    c.last_token().map(tx0_syntax::SyntaxToken::text),
                    Some(b"CBC" | b"CTR" | b"GCM" | b"OFB" | b"CFB" | b"CFB8")
                )
            }) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if crate::api::callee(scopes, call)
                .is_some_and(|p| p.starts_with("cryptography.hazmat.primitives.ciphers.modes."))
            {
                cx.report(arg, "this IV or nonce is written in the source, so every message reuses it")
                    .emit();
            }
        }
    }
}

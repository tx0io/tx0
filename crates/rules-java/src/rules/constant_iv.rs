use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_INIT, CLASS_TYPE, NEW_ARRAY_EXPR, NEW_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::strings::is_constant_text;
use crate::syntax::{Call, unparen};

/// `new IvParameterSpec(new byte[16])` or `new IvParameterSpec("0123456789abcdef".getBytes())`
/// uses the same initialization vector for every message. With CBC mode, equal leading
/// blocks of two messages then encrypt to equal cipher text; with GCM or CTR, reusing it
/// with one key gives the key stream away (CWE-329). A fresh random vector per message,
/// from `SecureRandom`, sent along with the cipher text, avoids both.
///
/// Reported are `IvParameterSpec` and `GCMParameterSpec` created from an array literal, a
/// new zero-filled array, or the bytes of a string literal.
pub(crate) struct ConstantIv(RuleInfo);

impl ConstantIv {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-iv",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "an initialization vector is built from constant bytes, so every message uses the same one",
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

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(ty) = new.child(CLASS_TYPE) else { continue };
            let gcm = names_type(&scopes, ty, "javax.crypto.spec.GCMParameterSpec");
            if !gcm && !names_type(&scopes, ty, "javax.crypto.spec.IvParameterSpec") {
                continue;
            }
            let Some(args) = new.child(tx0_java::kind::ARG_LIST) else { continue };
            let Some(bytes) = args.children().nth(usize::from(gcm)) else { continue };
            if !constant_bytes(bytes) {
                continue;
            }
            cx.report(bytes, "the initialization vector is the same for every message")
                .note("draw a fresh one from `SecureRandom` for each message")
                .emit();
        }
    }
}

fn constant_bytes(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == ARRAY_INIT {
        return true;
    }
    if expr.kind() == NEW_ARRAY_EXPR {
        return true;
    }
    Call::of(expr).is_some_and(|c| c.named("getBytes") && c.receiver.is_some_and(is_constant_text))
}

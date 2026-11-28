use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes, Target};
use crate::syntax::{called, method_call, unparen};

/// `block, _ := aes.NewCipher(key); block.Encrypt(dst, src)`: a block cipher used directly
/// encrypts one block on its own, and applied block by block it turns equal blocks of the
/// message into equal blocks of ciphertext, which shows its structure. An authenticated
/// mode such as `cipher.NewGCM(block)` encrypts whole messages safely.
///
/// Reported is a call of `Encrypt` or `Decrypt` on a variable declared with the result of
/// `aes.NewCipher`, `des.NewCipher` or `des.NewTripleDESCipher`.
pub(crate) struct RawBlockEncryption(RuleInfo);

impl RawBlockEncryption {
    pub(crate) fn new() -> Self {
        Self(info(
            "raw-block-encryption",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "data is encrypted with a block cipher directly, without a mode of operation",
        ))
    }
}

impl Default for RawBlockEncryption {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RawBlockEncryption {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"crypto/aes") && !scope::imports(tree, b"crypto/des") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((block, b"Encrypt" | b"Decrypt")) = method_call(call) else { continue };
            let block = unparen(block);
            if block.kind() != NAME {
                continue;
            }
            let Target::Decl(decl) = scopes.resolve(block) else { continue };
            let Some(value) = crate::syntax::declared_call(decl) else { continue };
            let made = matches!(
                called(&scopes, value),
                Some((b"crypto/aes", b"NewCipher") | (b"crypto/des", b"NewCipher" | b"NewTripleDESCipher"))
            );
            if made {
                cx.report(call, "the block cipher is applied directly, one block at a time")
                    .note("encrypt with an authenticated mode such as `cipher.NewGCM`")
                    .emit();
            }
        }
    }
}

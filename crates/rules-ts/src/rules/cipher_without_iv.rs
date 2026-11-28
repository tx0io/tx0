use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};

/// `crypto.createCipher(algorithm, password)` derives both the key and the initialization
/// vector from the password with one round of MD5 and no salt. The same password always
/// gives the same key stream, and the key is cheap to guess. Node deprecated the function
/// for this reason and later removed it; `createCipheriv` with a random IV replaces it.
///
/// Reported are calls of `createCipher` and `createDecipher` on a receiver named `crypto`.
pub(crate) struct CipherWithoutIv(RuleInfo);

impl CipherWithoutIv {
    pub(crate) fn new() -> Self {
        Self(info(
            "cipher-without-iv",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "`createCipher` derives key and IV from a password, without salt",
        ))
    }
}

impl Default for CipherWithoutIv {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CipherWithoutIv {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
            .tokens(&["createCipher", "createDecipher"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["createCipher", "createDecipher"]) {
            let on_crypto = calls::receiver(call)
                .and_then(calls::path)
                .is_some_and(|p| p.last() == Some(&&b"crypto"[..]));
            if !on_crypto {
                continue;
            }
            let Some(callee) = calls::callee(call) else { continue };
            cx.report(
                callee,
                "the key and IV are derived from the password without salt; use `createCipheriv`",
            )
            .emit();
        }
    }
}

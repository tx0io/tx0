use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};

/// DES and triple DES have blocks small enough to collide in practice, RC4 and RC2 leak
/// their key stream, Blowfish has 64-bit blocks too, and ECB mode encrypts equal blocks
/// to equal output so that patterns in the data stay visible. Data encrypted this way is
/// not confidential.
///
/// Reported are `createCipheriv` and `createDecipheriv` from Node's `crypto` module with
/// such an algorithm name as a literal: names starting with `des`, `rc2`, `rc4`, `bf` or
/// `blowfish`, `cast` and `idea`, and any name ending in `-ecb`.
pub(crate) struct BrokenCipher(RuleInfo);

impl BrokenCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "broken-cipher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "data is encrypted with DES, RC4, Blowfish or in ECB mode",
        ))
    }
}

impl Default for BrokenCipher {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a cipher name names a broken algorithm or mode.
fn broken(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["des", "rc2", "rc4", "bf", "blowfish", "cast", "idea"]
        .iter()
        .any(|p| name == *p || name.starts_with(&format!("{p}-")) || (*p != "bf" && name.starts_with(p)))
        || name.ends_with("-ecb")
}

impl Rule for BrokenCipher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR])
            .tokens(&["createCipheriv", "createDecipheriv"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["createCipheriv", "createDecipheriv"]) {
            let Some(first) = calls::args(call).first().copied() else { continue };
            let Some(algorithm) = calls::string(first) else { continue };
            if broken(&algorithm) {
                cx.report(
                    first,
                    format!("`{algorithm}` does not keep data confidential; use AES in GCM mode"),
                )
                .emit();
            }
        }
    }
}

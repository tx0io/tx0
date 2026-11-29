use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};

/// MD5 and SHA-1 have practical collision attacks, and MD4 and MD2 are broken entirely.
/// A digest made with them does not prove that data is unchanged or authentic, and fast
/// hashes of any kind are unsuited to storing passwords.
///
/// Reported are `createHash` and `createHmac` from Node's `crypto` module with one of
/// these algorithm names as a literal, and `crypto.subtle.digest` with `"SHA-1"`. A hash
/// used only as a cache key or checksum is not a security problem, which is why the rule
/// is not in the default tier.
pub(crate) struct BrokenHashFunction(RuleInfo);

impl BrokenHashFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "broken-hash-function",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-328"],
            "a digest is computed with MD5, SHA-1 or another algorithm with known collisions",
        ))
    }
}

impl Default for BrokenHashFunction {
    fn default() -> Self {
        Self::new()
    }
}

const BROKEN: [&str; 7] = ["md2", "md4", "md5", "sha1", "sha-1", "rsa-md5", "rsa-sha1"];

impl Rule for BrokenHashFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&[
            "createHash",
            "createHmac",
            "digest",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["createHash", "createHmac", "digest"]) {
            let Some(first) = calls::args(call).first().copied() else { continue };
            let Some(algorithm) = calls::string(first) else { continue };
            let lower = algorithm.to_ascii_lowercase();
            if !BROKEN.contains(&lower.as_str()) {
                continue;
            }
            if calls::name(call) == Some(b"digest") {
                let path = calls::callee(call).and_then(calls::path);
                if !path.is_some_and(|p| calls::ends_with(&p, &["subtle", "digest"])) {
                    continue;
                }
            }
            cx.report(first, format!("`{algorithm}` has known collision attacks; use SHA-256 or stronger"))
                .emit();
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::ASSIGN_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, operation};

use super::info;

/// `TokenValidationParameters` decide which tokens an API accepts. With `ValidateIssuer`,
/// `ValidateAudience`, `ValidateLifetime`, `ValidateIssuerSigningKey`, `RequireSignedTokens`
/// or `RequireExpirationTime` set to `false`, tokens from other issuers, for other services,
/// expired or unsigned ones pass; `RequireHttpsMetadata = false` fetches signing keys over
/// plain HTTP.
pub(crate) struct TokenValidationDisabled(RuleInfo);

impl TokenValidationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "token-validation-disabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-347"],
            "a security token check is switched off: issuer, audience, lifetime, signature or HTTPS metadata",
        ))
    }
}

impl Default for TokenValidationDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TokenValidationDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Validate", "Require"]) {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator != "=" || bool_value(op.right) != Some(false) {
                continue;
            }
            let target = op.left.text();
            let name = target.rsplit(|&b| b == b'.').next().unwrap_or(target);
            if SETTINGS.iter().any(|s| s.as_bytes() == name) {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(assign, format!("`{shown}` is switched off")).emit();
            }
        }
    }
}

const SETTINGS: [&str; 7] = [
    "ValidateIssuer",
    "ValidateAudience",
    "ValidateLifetime",
    "ValidateIssuerSigningKey",
    "RequireSignedTokens",
    "RequireExpirationTime",
    "RequireHttpsMetadata",
];

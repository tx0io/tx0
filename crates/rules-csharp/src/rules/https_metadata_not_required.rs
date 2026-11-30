use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, IF_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{bool_value, condition, operation, text_has};

/// JWT bearer and `OpenID Connect` authentication download the signing keys of the token
/// issuer from its metadata address. `RequireHttpsMetadata = false` allows that download over
/// plain HTTP, where anyone on the path can hand over keys of their own and then sign tokens
/// the application accepts. Assignments inside a check for the development environment
/// are left alone.
pub(crate) struct HttpsMetadataNotRequired(RuleInfo);

impl HttpsMetadataNotRequired {
    pub(crate) fn new() -> Self {
        Self(info(
            "https-metadata-not-required",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-319"],
            "the signing keys of an authentication issuer may be fetched over plain HTTP",
        ))
    }
}

impl Default for HttpsMetadataNotRequired {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HttpsMetadataNotRequired {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["RequireHttpsMetadata"]) {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|op| op.operator == "=") else { continue };
            let left = op.left.text();
            if !(left == b"RequireHttpsMetadata" || left.ends_with(b".RequireHttpsMetadata"))
                || bool_value(op.right) != Some(false)
            {
                continue;
            }
            let development = assign.ancestors().any(|a| {
                a.kind() == IF_STMT
                    && condition(a).is_some_and(|c| c.text().windows(11).any(|w| w == b"Development"))
            });
            if !development {
                cx.report(assign, "the issuer's signing keys may be fetched over plain HTTP")
                    .note("keep `RequireHttpsMetadata` on and serve the metadata over HTTPS")
                    .emit();
            }
        }
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{MEMBER_EXPR, NEW_EXPR};

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// A bucket with public read access, a public canned ACL or switched-off public access
/// blocks serves its objects to everyone who guesses or finds their names. Leaked data from
/// S3 is one of the most common cloud incidents.
///
/// Reported are `Bucket` and `CfnBucket` constructs with `publicReadAccess: true`, an
/// `accessControl` of `PUBLIC_READ`, `PUBLIC_READ_WRITE` or `AUTHENTICATED_READ`, or a
/// `blockPublicAccess` that sets one of its blocks to `false`, in files that use the CDK.
pub(crate) struct PublicStorageBucket(RuleInfo);

impl PublicStorageBucket {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-storage-bucket",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-732"],
            "an S3 bucket is defined so that anyone on the internet can read it",
        ))
    }
}

impl Default for PublicStorageBucket {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicStorageBucket {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") {
            return;
        }
        for construct in cx.nodes_of(NEW_EXPR) {
            if !matches!(crate::syntax::callee_name(construct), Some("Bucket" | "CfnBucket")) {
                continue;
            }
            let Some(props) = calls::args(construct).get(2).copied() else { continue };
            let public_read = calls::property(props, "publicReadAccess")
                .is_some_and(|v| constant(v) == Some(Constant::Bool(true)));
            let acl = calls::property(props, "accessControl").is_some_and(|v| {
                v.kind() == MEMBER_EXPR
                    && v.last_token().is_some_and(|t| {
                        matches!(t.text(), b"PUBLIC_READ" | b"PUBLIC_READ_WRITE" | b"AUTHENTICATED_READ")
                    })
                    || crate::syntax::string_constant(v).is_some_and(|s| {
                        matches!(s.as_str(), "PublicRead" | "PublicReadWrite" | "AuthenticatedRead")
                    })
            });
            let unblocked = calls::property(props, "blockPublicAccess")
                .or_else(|| calls::property(props, "publicAccessBlockConfiguration"))
                .is_some_and(|b| b.descendants().any(|n| constant(n) == Some(Constant::Bool(false))));
            if public_read || acl || unblocked {
                cx.report(construct, "this bucket can be read by anyone on the internet").emit();
            }
        }
    }
}

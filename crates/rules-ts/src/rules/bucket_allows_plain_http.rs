use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{NEW_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// S3 answers plain HTTP requests unless the bucket policy denies them. Data and
/// credentials sent that way can be read and changed on the network. `enforceSSL: true`
/// adds the denying policy.
///
/// Reported are `Bucket` constructs without `enforceSSL: true`, in files that use the CDK.
pub(crate) struct BucketAllowsPlainHttp(RuleInfo);

impl BucketAllowsPlainHttp {
    pub(crate) fn new() -> Self {
        Self(info(
            "bucket-allows-plain-http",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "an S3 bucket accepts requests over plain HTTP, because it does not enforce TLS",
        ))
    }
}

impl Default for BucketAllowsPlainHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BucketAllowsPlainHttp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") {
            return;
        }
        for construct in cx.nodes_of(NEW_EXPR) {
            if crate::syntax::callee_name(construct) != Some("Bucket") {
                continue;
            }
            let props = calls::args(construct).get(2).copied();
            if props
                .is_some_and(|p| p.kind() != OBJECT_EXPR || p.children().any(|c| c.kind() == SPREAD_ELEMENT))
            {
                continue;
            }
            let enforced = props
                .and_then(|p| calls::property(p, "enforceSSL"))
                .is_some_and(|v| constant(v) == Some(Constant::Bool(true)));
            if !enforced {
                cx.report(construct, "this bucket accepts requests over plain HTTP").emit();
            }
        }
    }
}

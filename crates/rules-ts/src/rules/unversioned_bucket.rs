use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{NEW_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// Without versioning, an overwritten or deleted object is gone. Versioning lets an
/// accidental or malicious change be undone.
///
/// Reported are `Bucket` constructs without `versioned: true`, in files that use the CDK.
pub(crate) struct UnversionedBucket(RuleInfo);

impl UnversionedBucket {
    pub(crate) fn new() -> Self {
        Self(info(
            "unversioned-bucket",
            Tier::Strict,
            Level::Warning,
            &["security"],
            "an S3 bucket keeps no earlier versions of its objects",
        ))
    }
}

impl Default for UnversionedBucket {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnversionedBucket {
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
            if !props
                .and_then(|p| calls::property(p, "versioned"))
                .is_some_and(|v| constant(v) == Some(Constant::Bool(true)))
            {
                cx.report(construct, "this bucket keeps no earlier versions of its objects").emit();
            }
        }
    }
}

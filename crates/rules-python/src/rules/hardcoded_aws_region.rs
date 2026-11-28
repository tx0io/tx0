use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::STRING_LIT;
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, keyword};
use crate::syntax::unparen;

use super::info;

/// A fixed `region_name` ties the code to one region and overrides the configuration that
/// environments set through `AWS_REGION` or profiles. Reading it from configuration lets the
/// same code run anywhere.
pub(crate) struct HardcodedAwsRegion(RuleInfo);

impl HardcodedAwsRegion {
    pub(crate) fn new() -> Self {
        Self(info(
            "hardcoded-aws-region",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a boto3 client, resource or session is created with a region written in the source",
        ))
    }
}

impl Default for HardcodedAwsRegion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HardcodedAwsRegion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("region_name") {
            return;
        }
        let mut scopes = None;
        let names = ["boto3.client", "boto3.resource", "boto3.Session", "boto3.session.Session"];
        for (call, _) in calls_named(cx, &mut scopes, &names) {
            if let Some(region) =
                keyword(call, b"region_name").map(unparen).filter(|r| r.kind() == STRING_LIT)
            {
                cx.report(region, "the region is written in the source instead of read from configuration")
                    .emit();
            }
        }
    }
}

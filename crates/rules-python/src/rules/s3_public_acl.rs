use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, method_call};

use super::info;

/// `BucketAccessControl.PUBLIC_READ`, `PUBLIC_READ_WRITE` and `AUTHENTICATED_READ` let anyone,
/// or anyone with any AWS account, read or write the bucket, and `grant_public_access()` does
/// the same through the policy. Public data is better served through a distribution with
/// narrow permissions.
pub(crate) struct S3PublicAcl(RuleInfo);

impl S3PublicAcl {
    pub(crate) fn new() -> Self {
        Self(info(
            "s3-public-acl",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "an AWS CDK S3 bucket is given an access control list or grant that opens it to everyone or to every AWS user",
        ))
    }
}

impl Default for S3PublicAcl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for S3PublicAcl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws_s3") || !imports_from(cx, "aws_cdk") {
            return;
        }
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            let Some(name) = attr.child_token(IDENT) else { continue };
            let public = matches!(name.text(), b"PUBLIC_READ" | b"PUBLIC_READ_WRITE" | b"AUTHENTICATED_READ")
                && attr.first_child().is_some_and(|b| b.text().ends_with(b"BucketAccessControl"));
            if public {
                cx.report(attr, "this access control opens the bucket to everyone or every AWS user").emit();
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if matches!(method_call(call), Some((_, b"grant_public_access"))) {
                cx.report(call, "this grant opens the bucket to everyone").emit();
            }
        }
    }
}

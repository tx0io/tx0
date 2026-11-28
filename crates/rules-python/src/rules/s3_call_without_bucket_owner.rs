use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{Args, imports_from, method_call};

use super::info;

/// Bucket names are global; if a bucket is deleted and its name taken by another account,
/// calls keep working against the stranger's bucket. `ExpectedBucketOwner=account_id` makes S3
/// refuse the request when the owner differs.
pub(crate) struct S3CallWithoutBucketOwner(RuleInfo);

impl S3CallWithoutBucketOwner {
    pub(crate) fn new() -> Self {
        Self(info(
            "s3-call-without-bucket-owner",
            Tier::Strict,
            Level::Note,
            &["security"],
            "a boto3 S3 call names a bucket without `ExpectedBucketOwner`, so it would also act on a bucket of the same name in another account",
        ))
    }
}

impl Default for S3CallWithoutBucketOwner {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for S3CallWithoutBucketOwner {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Bucket=") || !imports_from(cx, "boto3") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            if !matches!(
                method,
                b"get_object"
                    | b"put_object"
                    | b"delete_object"
                    | b"head_object"
                    | b"copy_object"
                    | b"list_objects_v2"
                    | b"upload_file"
                    | b"download_file"
            ) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("Bucket").is_some()
                && args.keyword("ExpectedBucketOwner").is_none()
                && !args.unpacked
            {
                cx.report(call, "this S3 call does not check who owns the bucket").emit();
            }
        }
    }
}

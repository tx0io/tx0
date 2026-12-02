use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, DICT_ENTRY, DICT_EXPR, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, imports_from, method_call, sole_value};
use crate::scope::Scopes;
use crate::syntax::{string_value, unparen};

/// `s3.put_object(Bucket=b, Key=k, Body=data, ACL="public-read")` makes the object
/// readable by anyone on the internet who knows or guesses its URL (CWE-732). Data meant
/// for the public is better served through a distribution with narrow permissions, and
/// short-lived presigned URLs share single objects.
///
/// Reported is an `ACL` of `"public-read"`, `"public-read-write"` or
/// `"authenticated-read"`, written there or as a name bound once to it, given to
/// `put_object`, `copy_object`, `create_multipart_upload`, `put_object_acl`,
/// `create_bucket` or `put_bucket_acl` of a client, to `put`, `create`, `copy_from` or
/// `initiate_multipart_upload` of a resource object, or in the `ExtraArgs` dict of
/// `upload_file`, `upload_fileobj` or `copy`, in a file that imports `boto3` or
/// `aioboto3`.
pub(crate) struct S3ObjectPublicAcl(RuleInfo);

impl S3ObjectPublicAcl {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "s3-object-public-acl",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-732"],
            "an S3 object or bucket is written with an access list that lets anyone read it",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for S3ObjectPublicAcl {
    fn default() -> Self {
        Self::new()
    }
}

const ACL_METHODS: &[&[u8]] = &[
    b"put_object",
    b"copy_object",
    b"create_multipart_upload",
    b"put_object_acl",
    b"create_bucket",
    b"put_bucket_acl",
];
const EXTRA_ARGS_METHODS: &[&[u8]] = &[b"upload_file", b"upload_fileobj", b"copy"];
/// Methods of the resource objects (`Object`, `Bucket`, `ObjectAcl`, `BucketAcl`) that take
/// an `ACL`.
const RESOURCE_METHODS: &[&[u8]] = &[b"put", b"create", b"copy_from", b"initiate_multipart_upload"];
const PUBLIC: &[&[u8]] = &[b"public-read", b"public-read-write", b"authenticated-read"];

impl Rule for S3ObjectPublicAcl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["ACL"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "boto3") && !imports_from(cx, "aioboto3") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            let Some(args) = Args::of(call) else { continue };
            let acl = if ACL_METHODS.contains(&method) || RESOURCE_METHODS.contains(&method) {
                args.keyword("ACL")
            } else if EXTRA_ARGS_METHODS.contains(&method) {
                args.keyword("ExtraArgs").and_then(extra_acl)
            } else {
                continue;
            };
            let Some(acl) = acl.map(unparen) else { continue };
            // A name bound once to the string, as in `ACL=PUBLIC`.
            let literal = if acl.kind() == NAME {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                sole_value(scopes, acl).map(unparen)
            } else {
                Some(acl)
            };
            let Some(value) = literal.and_then(string_value).filter(|v| PUBLIC.contains(&v.value.as_slice()))
            else {
                continue;
            };
            let text = String::from_utf8_lossy(&value.value).into_owned();
            cx.report(acl, format!("the access list `{text}` lets anyone read what is written here"))
                .note("keep objects private and share them through presigned URLs or a distribution")
                .emit();
        }
    }
}

/// The value of the key `"ACL"` in an `ExtraArgs` dict display.
fn extra_acl(extra: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let extra = unparen(extra);
    if extra.kind() != DICT_EXPR {
        return None;
    }
    extra.children().filter(|e| e.kind() == DICT_ENTRY).find_map(|entry| {
        let mut parts = entry.children();
        let key = parts.next()?;
        (string_value(unparen(key))?.value == b"ACL").then(|| parts.next()).flatten()
    })
}

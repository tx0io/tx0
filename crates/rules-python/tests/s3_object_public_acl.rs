mod common;

use common::example;

#[test]
fn s3_object_public_acl() {
    example(
        "s3-object-public-acl",
        r#"
import boto3

s3 = boto3.client("s3")


def export(bucket, key, data, path):
    s3.put_object(Bucket=bucket, Key=key, Body=data, ACL="public-read")  # want "the access list `public-read` lets anyone read what is written here"
    s3.upload_file(path, bucket, key, ExtraArgs={"ACL": "public-read-write"})  # want "the access list `public-read-write` lets anyone read"
    s3.put_object(Bucket=bucket, Key=key, Body=data, ACL="private")
    s3.put_object(Bucket=bucket, Key=key, Body=data)
    s3.upload_file(path, bucket, key, ExtraArgs={"ContentType": "text/csv"})


PUBLIC = "public-read-write"


def variants(bucket, key, data):
    s3.put_bucket_acl(Bucket=bucket, ACL=PUBLIC)  # want "the access list `public-read-write` lets anyone read"
    resource = boto3.resource("s3")
    resource.BucketAcl(bucket).put(ACL="public-read-write")  # want "the access list `public-read-write` lets anyone read"
    resource.Object(bucket, key).put(Body=data, ACL="public-read")  # want "the access list `public-read` lets anyone read"
    resource.Object(bucket, key).put(Body=data, ACL="private")
"#,
    );
    example(
        "s3-object-public-acl",
        r#"
def unrelated(store, data):
    store.put_object(Key="k", Body=data, ACL="public-read")
"#,
    );
}

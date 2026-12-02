mod common;

use common::example;

#[test]
fn tls_verify_disabled() {
    example(
        "tls-verify-disabled",
        r#"
import requests
import ssl


def fetch(url, context):
    requests.get(url, verify=False)  # want "`requests.get` is told not to check the server's certificate"
    requests.post(url, verify=True)
    ctx = ssl._create_unverified_context()  # want "`ssl._create_unverified_context` makes a context that checks no certificate"
    context.check_hostname = False  # want "setting `check_hostname` this way turns off a check of the TLS server"
    context.verify_mode = ssl.CERT_NONE  # want "setting `verify_mode` this way"
    context.verify_mode = ssl.CERT_REQUIRED
    return ctx
"#,
    );
}

#[test]
fn tls_verify_disabled_in_boto3() {
    example(
        "tls-verify-disabled",
        r#"
import boto3


def clients(endpoint):
    s3 = boto3.client("s3", endpoint_url=endpoint, verify=False)  # want "`boto3.client` is told not to check the server's certificate"
    table = boto3.resource("dynamodb", verify=False)  # want "`boto3.resource` is told not to check the server's certificate"
    sqs = boto3.client("sqs", verify="/etc/ssl/internal-ca.pem")
    return s3, table, sqs
"#,
    );
}

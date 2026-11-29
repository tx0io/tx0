mod common;

use common::example;

#[test]
fn s3_bucket_without_ssl() {
    example(
        "s3-bucket-without-ssl",
        r#"
from aws_cdk import aws_s3 as s3

def stack(scope):
    s3.Bucket(scope, "Logs")  # want "this bucket accepts requests over plain HTTP"
    s3.Bucket(scope, "Data", enforce_ssl=True)
"#,
    );
}

#[test]
fn s3_bucket_without_versioning() {
    example(
        "s3-bucket-without-versioning",
        r#"
from aws_cdk import aws_s3 as s3

def stack(scope):
    s3.Bucket(scope, "Logs")  # want "this bucket keeps no earlier versions"
    s3.Bucket(scope, "Data", versioned=True)
"#,
    );
}

#[test]
fn s3_public_acl() {
    example(
        "s3-public-acl",
        r#"
from aws_cdk import aws_s3 as s3

def stack(scope):
    a = s3.Bucket(scope, "A", access_control=s3.BucketAccessControl.PUBLIC_READ)  # want "this access control opens the bucket"
    b = s3.Bucket(scope, "B", access_control=s3.BucketAccessControl.PRIVATE)
    b.grant_public_access()  # want "this grant opens the bucket to everyone"
    return a
"#,
    );
}

#[test]
fn cdk_bucket_open_to_public_grants() {
    example(
        "cdk-bucket-open-to-public-grants",
        r#"
from aws_cdk import aws_s3 as s3

def stack(scope):
    s3.Bucket(scope, "A")  # want "public access to this bucket is not blocked"
    s3.Bucket(scope, "B", block_public_access=s3.BlockPublicAccess.BLOCK_ALL)
"#,
    );
}

#[test]
fn cdk_storage_unencrypted() {
    example(
        "cdk-storage-unencrypted",
        r#"
from aws_cdk import aws_ec2 as ec2, aws_rds as rds, aws_efs as efs, aws_sqs as sqs, aws_sns as sns

def stack(scope, vpc, key):
    ec2.Volume(scope, "V", availability_zone="a", size=1)  # want "this resource keeps its data unencrypted at rest"
    ec2.Volume(scope, "W", availability_zone="a", size=1, encrypted=True)
    rds.DatabaseInstance(scope, "D", engine=engine, vpc=vpc)  # want "unencrypted at rest"
    rds.DatabaseInstance(scope, "E", engine=engine, vpc=vpc, storage_encrypted=True)
    efs.FileSystem(scope, "F", vpc=vpc, encrypted=False)  # want "unencrypted at rest"
    efs.FileSystem(scope, "G", vpc=vpc)
    sqs.Queue(scope, "Q", encryption=sqs.QueueEncryption.UNENCRYPTED)  # want "unencrypted at rest"
    sqs.Queue(scope, "R")
    sns.Topic(scope, "T")  # want "unencrypted at rest"
    sns.Topic(scope, "U", master_key=key)
"#,
    );
}

#[test]
fn api_gateway_without_auth() {
    example(
        "api-gateway-without-auth",
        r#"
from aws_cdk import aws_apigateway as apigw

def stack(resource, integration):
    resource.add_method("GET", integration, authorization_type=apigw.AuthorizationType.NONE)  # want "this API method needs no authorization"
    resource.add_method("POST", integration, authorization_type=apigw.AuthorizationType.IAM)
"#,
    );
}

#[test]
fn admin_port_open_to_world() {
    example(
        "admin-port-open-to-world",
        r#"
from aws_cdk import aws_ec2 as ec2

def stack(sg):
    sg.add_ingress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(22))  # want "an administration port is open to every address"
    sg.add_ingress_rule(ec2.Peer.ipv4("0.0.0.0/0"), ec2.Port.tcp(3389))  # want "an administration port"
    sg.add_ingress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(443))
    sg.add_ingress_rule(ec2.Peer.ipv4("10.0.0.0/8"), ec2.Port.tcp(22))
"#,
    );
}

#[test]
fn security_group_open_egress() {
    example(
        "security-group-open-egress",
        r#"
from aws_cdk import aws_ec2 as ec2

def stack(scope, vpc):
    ec2.SecurityGroup(scope, "A", vpc=vpc, allow_all_outbound=True)  # want "this security group allows every outbound connection"
    ec2.SecurityGroup(scope, "B", vpc=vpc, allow_all_outbound=False)
"#,
    );
}

#[test]
fn cdk_public_network_access() {
    example(
        "cdk-public-network-access",
        r#"
from aws_cdk import aws_rds as rds

def stack(scope, vpc):
    rds.DatabaseInstance(scope, "D", vpc=vpc, publicly_accessible=True)  # want "this makes the resource reachable from the internet"
    rds.DatabaseInstance(scope, "E", vpc=vpc, publicly_accessible=False)
"#,
    );
}

#[test]
fn policy_allows_everything() {
    example(
        "policy-allows-everything",
        r#"
from aws_cdk import aws_iam as iam

POLICY = {
    "Statement": [
        {"Effect": "Allow", "Action": "*", "Resource": "arn:aws:s3:::x"},  # want "this policy statement allows every action"
        {"Effect": "Deny", "Action": "*", "Resource": "*"},
    ]
}

def stack():
    iam.PolicyStatement(actions=["s3:GetObject"], resources=["*"])  # want "this policy statement allows every resource"
    iam.PolicyStatement(actions=["s3:GetObject"], resources=["arn:aws:s3:::x/*"])
    iam.AnyPrincipal()  # want "this principal stands for everyone"
"#,
    );
}

#[test]
fn lambda_reserved_environment() {
    example(
        "lambda-reserved-environment",
        r#"
from aws_cdk import aws_lambda as lambda_

def stack(scope, code):
    lambda_.Function(
        scope,
        "F",
        code=code,
        environment={
            "AWS_REGION": "eu-west-1",  # want "Lambda reserves `AWS_REGION`"
            "TABLE": "orders",
        },
    )
"#,
    );
}

#[test]
fn hardcoded_aws_region() {
    example(
        "hardcoded-aws-region",
        r#"
import os
import boto3

a = boto3.client("s3", region_name="us-east-1")  # want "the region is written in the source"
b = boto3.client("s3", region_name=os.environ["AWS_REGION"])
c = boto3.client("s3")
"#,
    );
}

#[test]
fn s3_call_without_bucket_owner() {
    example(
        "s3-call-without-bucket-owner",
        r#"
import boto3

s3 = boto3.client("s3")

def read(key, owner):
    a = s3.get_object(Bucket="data", Key=key)  # want "this S3 call does not check who owns the bucket"
    b = s3.get_object(Bucket="data", Key=key, ExpectedBucketOwner=owner)
    return a, b
"#,
    );
}

#[test]
fn cloudwatch_reserved_namespace() {
    example(
        "cloudwatch-reserved-namespace",
        r#"
def publish(cloudwatch, value):
    cloudwatch.put_metric_data(Namespace="AWS/MyApp", MetricData=[value])  # want "`AWS/` namespaces are reserved"
    cloudwatch.put_metric_data(Namespace="MyApp", MetricData=[value])
"#,
    );
}

#[test]
fn async_lambda_handler() {
    example(
        "async-lambda-handler",
        r#"
async def lambda_handler(event, context):  # want "the Lambda runtime does not await an `async` handler"
    return {"statusCode": 200}

def handler(event, context):
    return {"statusCode": 200}

async def message_handler(message):
    return message
"#,
    );
}

#[test]
fn hardcoded_aws_key() {
    example(
        "hardcoded-aws-key",
        r#"
import boto3

KEY = "AKIAIOSFODNN7EXAMPLE"  # want "an AWS access key ID is written in the source"
client = boto3.client("s3", aws_secret_access_key="wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY")  # want "an AWS secret access key"
other = boto3.client("s3", aws_secret_access_key=secret)
"#,
    );
}

#[test]
fn list_call_without_pagination() {
    example(
        "list-call-without-pagination",
        r#"
import boto3

s3 = boto3.client("s3")

def keys(bucket):
    page = s3.list_objects_v2(Bucket=bucket)  # want "this reads only the first page of results"
    token = None
    while True:
        more = s3.list_objects_v2(Bucket=bucket, ContinuationToken=token)
        token = more.get("NextContinuationToken")
        if not token:
            break
    return page
"#,
    );
}

#[test]
fn client_created_in_handler() {
    example(
        "client-created-in-handler",
        r#"
import boto3

TABLE = boto3.resource("dynamodb").Table("orders")

def handler(event, context):
    s3 = boto3.client("s3")  # want "this client is created on every invocation"
    return s3.list_buckets()

def helper():
    return boto3.client("sqs")
"#,
    );
}

#[test]
fn empty_database_password() {
    example(
        "empty-database-password",
        r#"
import psycopg2
from sqlalchemy import create_engine

a = psycopg2.connect(host="db", user="app", password="")  # want "the database password is empty"
b = psycopg2.connect(host="db", user="app", password=secret)
engine = create_engine("postgresql://app:@db/orders")  # want "the connection URL gives a user with an empty password"
other = create_engine("postgresql://app:pw@db/orders")
"#,
    );
}

#[test]
fn ldap_anonymous_bind() {
    example(
        "ldap-anonymous-bind",
        r#"
import ldap
import ldap3

def login(user, password):
    conn = ldap.initialize("ldap://example.com")
    conn.simple_bind_s()  # want "this bind sends no password"
    conn.simple_bind_s(user, "")  # want "this bind sends no password"
    conn.simple_bind_s(user, password)
    c = ldap3.Connection(server)  # want "this connection binds without a user"
    d = ldap3.Connection(server, user, password)
    return c, d
"#,
    );
}

#[test]
fn weak_password_hasher() {
    example(
        "weak-password-hasher",
        r#"
from django.contrib.auth.hashers import make_password
from werkzeug.security import generate_password_hash

PASSWORD_HASHERS = [
    "django.contrib.auth.hashers.MD5PasswordHasher",  # want "the first hasher, used for new passwords, is fast or unsalted"
    "django.contrib.auth.hashers.PBKDF2PasswordHasher",
]

def store(pw):
    a = make_password(pw, None, "unsalted_md5")  # want "this stores passwords in plain text or with a fast hash"
    b = generate_password_hash(pw, method="plain")  # want "this stores passwords"
    c = generate_password_hash(pw)
    return a, b, c
"#,
    );
}

#[test]
fn public_temp_path() {
    example(
        "public-temp-path",
        r#"
import os
import tempfile

def save(data):
    with open("/tmp/report.txt", "w") as f:  # want "a fixed name in a shared temporary directory"
        f.write(data)
    fd = os.open("/var/tmp/app.lock", os.O_CREAT)  # want "a fixed name in a shared temporary directory"
    with tempfile.NamedTemporaryFile() as g:
        g.write(data)
    return fd
"#,
    );
}

#[test]
fn graphiql_explorer_on() {
    example(
        "graphiql-explorer-on",
        r#"
from graphene_django.views import GraphQLView

urlpatterns = [
    path("graphql", GraphQLView.as_view(graphiql=True)),  # want "the GraphQL explorer publishes the schema"
    path("api", GraphQLView.as_view(graphiql=False)),
]
"#,
    );
}

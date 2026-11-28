mod common;

use common::example;

#[test]
fn public_storage_bucket() {
    example(
        "public-storage-bucket",
        r#"
import * as s3 from "aws-cdk-lib/aws-s3";
declare const stack: any;
export const site = new s3.Bucket(stack, "Site", { publicReadAccess: true }); // want "this bucket can be read by anyone"
export const logs = new s3.Bucket(stack, "Logs", { enforceSSL: true });
"#,
    );
}

#[test]
fn bucket_allows_plain_http() {
    example(
        "bucket-allows-plain-http",
        r#"
import * as s3 from "aws-cdk-lib/aws-s3";
declare const stack: any;
export const data = new s3.Bucket(stack, "Data", {}); // want "this bucket accepts requests over plain HTTP"
export const safe = new s3.Bucket(stack, "Safe", { enforceSSL: true });
"#,
    );
}

#[test]
fn unversioned_bucket() {
    example(
        "unversioned-bucket",
        r#"
import * as s3 from "aws-cdk-lib/aws-s3";
declare const stack: any;
export const data = new s3.Bucket(stack, "Data", { enforceSSL: true }); // want "this bucket keeps no earlier versions"
export const kept = new s3.Bucket(stack, "Kept", { versioned: true });
"#,
    );
}

#[test]
fn unencrypted_cloud_storage() {
    example(
        "unencrypted-cloud-storage",
        r#"
import * as ec2 from "aws-cdk-lib/aws-ec2";
declare const stack: any;
export const disk = new ec2.Volume(stack, "Disk", { availabilityZone: "eu-west-1a", encrypted: false }); // want "this resource stores its data without encryption at rest"
export const safe = new ec2.Volume(stack, "Safe", { availabilityZone: "eu-west-1a", encrypted: true });
"#,
    );
}

#[test]
fn unencrypted_messaging() {
    example(
        "unencrypted-messaging",
        r#"
import * as sns from "aws-cdk-lib/aws-sns";
declare const stack: any;
declare const key: any;
export const alerts = new sns.Topic(stack, "Alerts", { displayName: "alerts" }); // want "this resource keeps its data without encryption at rest"
export const safe = new sns.Topic(stack, "Safe", { masterKey: key });
"#,
    );
}

#[test]
fn api_without_authorization() {
    example(
        "api-without-authorization",
        r#"
import * as apigw from "aws-cdk-lib/aws-apigateway";
declare const api: any;
declare const handler: any;
api.root.addMethod("GET", handler, { authorizationType: apigw.AuthorizationType.NONE }); // want "this API method can be called without authorization"
api.root.addMethod("POST", handler, { authorizationType: apigw.AuthorizationType.IAM });
"#,
    );
}

#[test]
fn policy_allows_all_actions() {
    example(
        "policy-allows-all-actions",
        r#"
import * as iam from "aws-cdk-lib/aws-iam";
export const all = new iam.PolicyStatement({ actions: ["*"], resources: ["arn:aws:s3:::b/*"] }); // want "this statement allows every action"
export const read = new iam.PolicyStatement({ actions: ["s3:GetObject"], resources: ["arn:aws:s3:::b/*"] });
"#,
    );
}

#[test]
fn policy_on_all_resources() {
    example(
        "policy-on-all-resources",
        r#"
import * as iam from "aws-cdk-lib/aws-iam";
export const any = new iam.PolicyStatement({ actions: ["s3:PutObject"], resources: ["*"] }); // want "this statement applies to every resource"
"#,
    );
}

#[test]
fn policy_public_principal() {
    example(
        "policy-public-principal",
        r#"
import * as iam from "aws-cdk-lib/aws-iam";
export const open = new iam.PolicyStatement({ actions: ["s3:GetObject"], principals: [new iam.AnyPrincipal()], resources: ["arn:aws:s3:::b/*"] }); // want "this statement grants access to everyone"
"#,
    );
}

#[test]
fn admin_port_open_to_world() {
    example(
        "admin-port-open-to-world",
        r#"
import { Peer, Port } from "aws-cdk-lib/aws-ec2";
declare const group: any;
group.addIngressRule(Peer.anyIpv4(), Port.tcp(22)); // want "this opens an administration port to the whole internet"
group.addIngressRule(Peer.anyIpv4(), Port.tcp(443));
"#,
    );
}

#[test]
fn publicly_accessible_resource() {
    example(
        "publicly-accessible-resource",
        r#"
import * as rds from "aws-cdk-lib/aws-rds";
declare const stack: any;
declare const engine: any;
export const db = new rds.DatabaseInstance(stack, "Db", { engine, publiclyAccessible: true }); // want "`publiclyAccessible` makes this resource reachable"
"#,
    );
}

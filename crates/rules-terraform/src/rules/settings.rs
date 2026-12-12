//! Rules that check one setting of a kind of resource, as a table.
//!
//! Each row names the resource types, the settings it reads (a path through nested blocks
//! to an attribute) with the test that makes a finding, and the message. A setting whose
//! value is not a literal is unknown and gives no finding.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{at_attribute, info, report_all, resources};
use crate::syntax::{Block, Value};

/// When a setting gives a finding.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Test {
    True,
    False,
    /// False, or not set where the provider's default is off.
    FalseOrMissing,
    /// True, or not set where the provider's default is on.
    TrueOrMissing,
    /// Not set at all.
    Missing,
    /// A nested block that is not there.
    NoBlock,
    /// One of these strings.
    OneOf(&'static [&'static str]),
    /// Anything but these strings, or not set.
    NotOneOf(&'static [&'static str]),
    /// A string or list of strings that mentions one of these.
    Mentions(&'static [&'static str]),
    /// A non-empty string.
    NonEmpty,
    /// A non-empty string that is not a placeholder such as `CHANGE_ME`.
    Secret,
    /// An object with this key set to true.
    KeyTrue(&'static str),
    /// An object with this key set to false.
    KeyFalse(&'static str),
}

impl Test {
    fn matches(self, block: Block<'_>, path: &[&str]) -> bool {
        // A `dynamic` block in place of a missing one may well set the value.
        let mut current = block;
        for key in &path[..path.len().saturating_sub(1)] {
            match current.block(key) {
                Some(inner) => current = inner,
                None if current.blocks("dynamic").any(|d| d.labels().first().is_some_and(|l| l == key)) => {
                    return false;
                }
                None => break,
            }
        }
        if let Test::NoBlock = self {
            if block.blocks("dynamic").any(|d| d.labels().first().is_some_and(|l| l == path[0])) {
                return false;
            }
            return path.iter().try_fold(block, |b, key| b.block(key)).is_none();
        }
        let value = block.path(path);
        match self {
            Test::True => value.is_true(),
            Test::False => value.is_false(),
            Test::FalseOrMissing => value.is_false() || value == Value::Missing,
            Test::TrueOrMissing => value.is_true() || value == Value::Missing,
            Test::Missing => value == Value::Missing,
            Test::NoBlock => false,
            Test::OneOf(options) => {
                value.as_str().is_some_and(|s| options.iter().any(|o| o.eq_ignore_ascii_case(s)))
            }
            Test::NotOneOf(options) => match &value {
                Value::Missing => true,
                v => v.as_str().is_some_and(|s| !options.contains(&s)),
            },
            Test::Mentions(words) => value.strings().iter().any(|s| words.iter().any(|w| s.contains(w))),
            Test::NonEmpty => value.as_str().is_some_and(|s| !s.is_empty()),
            Test::Secret => value.as_str().is_some_and(|s| !s.is_empty() && !placeholder(s)),
            Test::KeyTrue(key) => value.get(key).is_some_and(Value::is_true),
            Test::KeyFalse(key) => value.get(key).is_some_and(Value::is_false),
        }
    }
}

/// Whether a value stands for a secret to be filled in: `CHANGE_ME`, `<password>`,
/// `REPLACE_ME`, `TODO`, `xxxx`.
fn placeholder(value: &str) -> bool {
    let lower = value.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    (value.starts_with('<') && value.ends_with('>'))
        || lower.is_empty()
        || ["changeme", "replaceme", "todo", "placeholder", "yourpassword", "password"]
            .contains(&lower.as_str())
        || lower.chars().all(|c| c == 'x')
}

/// A row of the table.
#[derive(Debug)]
pub(crate) struct Setting {
    id: &'static str,
    tier: Tier,
    tags: &'static [&'static str],
    summary: &'static str,
    types: &'static [&'static str],
    /// The settings to read, each with its test; the first that matches gives the finding.
    checks: &'static [(&'static [&'static str], Test)],
    /// Leaves a resource alone when this holds, such as a listener that only redirects.
    unless: Option<fn(Block<'_>) -> bool>,
    /// What the finding says, after the resource's address.
    message: &'static str,
}

const R: Tier = Tier::Recommended;
const S: Tier = Tier::Strict;

const fn row(
    id: &'static str,
    tier: Tier,
    tags: &'static [&'static str],
    summary: &'static str,
    types: &'static [&'static str],
    checks: &'static [(&'static [&'static str], Test)],
    message: &'static str,
) -> Setting {
    Setting { id, tier, tags, summary, types, checks, unless: None, message }
}

// A `const fn` cannot drop a struct field by field, so the row is taken whole.
#[allow(clippy::needless_pass_by_value)]
const fn row_unless(setting: Setting, unless: fn(Block<'_>) -> bool) -> Setting {
    Setting { unless: Some(unless), ..setting }
}

const OLD_LB_POLICIES: &[&str] = &[
    "ELBSecurityPolicy-2015-05",
    "ELBSecurityPolicy-2016-08",
    "ELBSecurityPolicy-TLS-1-0-2015-04",
    "ELBSecurityPolicy-TLS-1-1-2017-01",
    "ELBSecurityPolicy-FS-2018-06",
    "ELBSecurityPolicy-FS-1-1-2019-08",
];

const DB_ENGINES: &[&str] = &["aws_db_instance", "aws_rds_cluster"];
const WEB_APPS: &[&str] = &[
    "azurerm_app_service",
    "azurerm_linux_web_app",
    "azurerm_windows_web_app",
    "azurerm_function_app",
    "azurerm_linux_function_app",
    "azurerm_windows_function_app",
];
const INSTANCES: &[&str] = &["aws_instance", "aws_launch_template", "aws_launch_configuration"];
const SEARCH: &[&str] = &["aws_elasticsearch_domain", "aws_opensearch_domain"];
const LISTENERS: &[&str] = &["aws_lb_listener", "aws_alb_listener"];

fn redirects(block: Block<'_>) -> bool {
    block.blocks("default_action").any(|a| a.value("type").as_str() == Some("redirect"))
}

fn asymmetric(block: Block<'_>) -> bool {
    block.value("customer_master_key_spec").as_str().is_some_and(|s| s != "SYMMETRIC_DEFAULT")
}

/// An Autopilot cluster enforces network policies with its own dataplane, whatever
/// `network_policy` says.
fn autopilot(block: Block<'_>) -> bool {
    block.value("enable_autopilot").is_true()
}

/// Cloud KMS rotates only keys for symmetric encryption; a key for signing or asymmetric
/// decryption takes no rotation period.
fn not_for_encryption(block: Block<'_>) -> bool {
    block.value("purpose").as_str().is_some_and(|p| p != "ENCRYPT_DECRYPT")
}

fn preflight(block: Block<'_>) -> bool {
    block.value("http_method").as_str() == Some("OPTIONS") || block.value("api_key_required").is_true()
}

fn not_application(block: Block<'_>) -> bool {
    block.value("load_balancer_type").as_str().is_some_and(|t| t != "application")
}

fn restricted_endpoint(block: Block<'_>) -> bool {
    let cidrs = block.path(&["vpc_config", "public_access_cidrs"]);
    !matches!(cidrs, Value::Missing) && !cidrs.strings().iter().any(|c| c == "0.0.0.0/0")
}

pub(crate) static SETTINGS: &[Setting] = &[
    // AWS storage.
    row(
        "aws-s3-public-acl",
        R,
        &["security", "cwe-284"],
        "An S3 bucket's ACL lets anyone, or any AWS account, read it",
        &["aws_s3_bucket", "aws_s3_bucket_acl"],
        &[(&["acl"], Test::OneOf(&["public-read", "public-read-write", "authenticated-read", "website"]))],
        "the ACL makes the bucket's objects readable by others",
    ),
    row(
        "aws-s3-public-access-block-off",
        R,
        &["security", "cwe-284"],
        "A public access block of S3 turns one of its protections off",
        &["aws_s3_bucket_public_access_block", "aws_s3_account_public_access_block"],
        &[
            (&["block_public_acls"], Test::False),
            (&["block_public_policy"], Test::False),
            (&["ignore_public_acls"], Test::False),
            (&["restrict_public_buckets"], Test::False),
        ],
        "a protection against public access is turned off",
    ),
    row(
        "aws-s3-versioning-off",
        S,
        &["maintainability"],
        "Versioning of an S3 bucket is suspended, so overwritten objects are lost",
        &["aws_s3_bucket_versioning"],
        &[(&["versioning_configuration", "status"], Test::OneOf(&["Suspended", "Disabled"]))],
        "versioning is off, so deleted and overwritten objects cannot be restored",
    ),
    row(
        "aws-ebs-unencrypted",
        R,
        &["security", "cwe-311"],
        "An EBS volume is not encrypted",
        &["aws_ebs_volume"],
        &[(&["encrypted"], Test::FalseOrMissing)],
        "the volume is not encrypted at rest",
    ),
    row(
        "aws-instance-disk-unencrypted",
        R,
        &["security", "cwe-311"],
        "A disk of an EC2 instance is created unencrypted",
        &["aws_instance"],
        &[
            (&["root_block_device", "encrypted"], Test::False),
            (&["ebs_block_device", "encrypted"], Test::False),
        ],
        "a disk of the instance is not encrypted at rest",
    ),
    row(
        "aws-efs-unencrypted",
        R,
        &["security", "cwe-311"],
        "An EFS file system is not encrypted",
        &["aws_efs_file_system"],
        &[(&["encrypted"], Test::FalseOrMissing)],
        "the file system is not encrypted at rest",
    ),
    row(
        "aws-sns-unencrypted",
        S,
        &["security", "cwe-311"],
        "An SNS topic has no KMS key, so messages are not encrypted with a key you control",
        &["aws_sns_topic"],
        &[(&["kms_master_key_id"], Test::Missing)],
        "the topic does not encrypt messages with a KMS key",
    ),
    row(
        "aws-sqs-unencrypted",
        R,
        &["security", "cwe-311"],
        "An SQS queue turns its server-side encryption off",
        &["aws_sqs_queue"],
        &[(&["sqs_managed_sse_enabled"], Test::False)],
        "the queue stores messages unencrypted",
    ),
    row(
        "aws-dynamodb-recovery-off",
        S,
        &["maintainability"],
        "A DynamoDB table has no point-in-time recovery",
        &["aws_dynamodb_table"],
        &[(&["point_in_time_recovery", "enabled"], Test::FalseOrMissing)],
        "the table cannot be restored to an earlier point in time",
    ),
    // AWS databases.
    row(
        "aws-rds-public",
        R,
        &["security", "cwe-284"],
        "An RDS database instance is reachable from the internet",
        &["aws_db_instance", "aws_rds_cluster_instance"],
        &[(&["publicly_accessible"], Test::True)],
        "the database gets a public address",
    ),
    row(
        "aws-rds-unencrypted",
        R,
        &["security", "cwe-311"],
        "An RDS, DocumentDB or Neptune database stores its data unencrypted",
        &["aws_db_instance", "aws_rds_cluster", "aws_docdb_cluster", "aws_neptune_cluster"],
        &[(&["storage_encrypted"], Test::FalseOrMissing)],
        "the database storage is not encrypted at rest",
    ),
    row(
        "aws-rds-backups-off",
        R,
        &["maintainability"],
        "An RDS database keeps no automated backups",
        DB_ENGINES,
        &[(&["backup_retention_period"], Test::OneOf(&["0"]))],
        "automated backups are off",
    ),
    row(
        "aws-rds-deletion-protection-off",
        S,
        &["maintainability"],
        "An RDS database can be deleted without turning a protection off first",
        DB_ENGINES,
        &[(&["deletion_protection"], Test::FalseOrMissing)],
        "deletion protection is off",
    ),
    row(
        "aws-redshift-unencrypted",
        R,
        &["security", "cwe-311"],
        "A Redshift cluster is not encrypted",
        &["aws_redshift_cluster"],
        &[(&["encrypted"], Test::FalseOrMissing)],
        "the cluster is not encrypted at rest",
    ),
    row(
        "aws-redshift-public",
        R,
        &["security", "cwe-284"],
        "A Redshift cluster is reachable from the internet",
        &["aws_redshift_cluster"],
        &[(&["publicly_accessible"], Test::True)],
        "the cluster gets a public address",
    ),
    row(
        "aws-elasticache-transit-unencrypted",
        S,
        &["security", "cwe-319"],
        "An ElastiCache replication group sends data unencrypted",
        &["aws_elasticache_replication_group"],
        &[(&["transit_encryption_enabled"], Test::FalseOrMissing)],
        "traffic to the cache is not encrypted",
    ),
    row(
        "aws-elasticache-rest-unencrypted",
        S,
        &["security", "cwe-311"],
        "An ElastiCache replication group stores data unencrypted",
        &["aws_elasticache_replication_group"],
        &[(&["at_rest_encryption_enabled"], Test::FalseOrMissing)],
        "the cache is not encrypted at rest",
    ),
    row(
        "aws-search-unencrypted",
        R,
        &["security", "cwe-311"],
        "An OpenSearch or Elasticsearch domain is not encrypted at rest",
        SEARCH,
        &[(&["encrypt_at_rest", "enabled"], Test::FalseOrMissing)],
        "the domain is not encrypted at rest",
    ),
    row(
        "aws-search-node-traffic-unencrypted",
        S,
        &["security", "cwe-319"],
        "The nodes of an OpenSearch or Elasticsearch domain talk unencrypted",
        SEARCH,
        &[(&["node_to_node_encryption", "enabled"], Test::FalseOrMissing)],
        "traffic between the nodes is not encrypted",
    ),
    // AWS logging and keys.
    row(
        "aws-cloudtrail-validation-off",
        R,
        &["security", "cwe-354"],
        "A CloudTrail trail does not validate its log files",
        &["aws_cloudtrail"],
        &[(&["enable_log_file_validation"], Test::FalseOrMissing)],
        "changes to the trail's log files cannot be detected",
    ),
    row(
        "aws-cloudtrail-single-region",
        S,
        &["security", "cwe-778"],
        "A CloudTrail trail records one region only",
        &["aws_cloudtrail"],
        &[(&["is_multi_region_trail"], Test::FalseOrMissing)],
        "activity in other regions is not recorded",
    ),
    row(
        "aws-cloudtrail-unencrypted",
        S,
        &["security", "cwe-311"],
        "A CloudTrail trail has no KMS key for its logs",
        &["aws_cloudtrail"],
        &[(&["kms_key_id"], Test::Missing)],
        "the logs are not encrypted with a key you control",
    ),
    row_unless(
        row(
            "aws-kms-rotation-off",
            R,
            &["security", "cwe-324"],
            "A symmetric KMS key is never rotated",
            &["aws_kms_key"],
            &[(&["enable_key_rotation"], Test::FalseOrMissing)],
            "the key material is never rotated",
        ),
        asymmetric,
    ),
    // AWS network endpoints.
    row_unless(
        row(
            "aws-lb-http-listener",
            R,
            &["security", "cwe-319"],
            "A load balancer listener serves plain HTTP instead of redirecting to HTTPS",
            LISTENERS,
            &[(&["protocol"], Test::OneOf(&["HTTP"]))],
            "the listener serves traffic unencrypted",
        ),
        redirects,
    ),
    row(
        "aws-lb-old-tls-policy",
        R,
        &["security", "cwe-326"],
        "A load balancer listener accepts TLS 1.0 or 1.1",
        LISTENERS,
        &[(&["ssl_policy"], Test::OneOf(OLD_LB_POLICIES))],
        "the TLS policy accepts outdated protocol versions",
    ),
    row_unless(
        row(
            "aws-lb-invalid-headers-kept",
            S,
            &["security"],
            "An application load balancer passes on HTTP headers that are not valid",
            &["aws_lb", "aws_alb"],
            &[(&["drop_invalid_header_fields"], Test::FalseOrMissing)],
            "invalid headers reach the targets, which helps request smuggling",
        ),
        not_application,
    ),
    row(
        "aws-imdsv1-allowed",
        R,
        &["security", "cwe-918"],
        "An EC2 instance allows the version 1 metadata service, which needs no session token",
        INSTANCES,
        &[(&["metadata_options", "http_tokens"], Test::OneOf(&["optional"]))],
        "the metadata service answers requests without a token, which SSRF can reach",
    ),
    row(
        "aws-imds-tokens-not-required",
        S,
        &["security", "cwe-918"],
        "An EC2 instance does not require tokens for its metadata service",
        INSTANCES,
        &[(&["metadata_options", "http_tokens"], Test::Missing)],
        "set `metadata_options { http_tokens = \"required\" }`",
    ),
    row(
        "aws-instance-public-ip",
        R,
        &["security"],
        "An EC2 instance gets a public IP address",
        &["aws_instance", "aws_launch_configuration"],
        &[(&["associate_public_ip_address"], Test::True)],
        "the instance is reachable from the internet directly",
    ),
    row(
        "aws-subnet-public-ip",
        S,
        &["security"],
        "A subnet gives every instance launched in it a public IP address",
        &["aws_subnet"],
        &[(&["map_public_ip_on_launch"], Test::True)],
        "instances in the subnet get public addresses",
    ),
    row_unless(
        row(
            "aws-eks-public-endpoint",
            R,
            &["security", "cwe-284"],
            "The API endpoint of an EKS cluster is open to the whole internet",
            &["aws_eks_cluster"],
            &[(&["vpc_config", "endpoint_public_access"], Test::TrueOrMissing)],
            "the Kubernetes API is reachable from any address",
        ),
        restricted_endpoint,
    ),
    row(
        "aws-eks-secrets-unencrypted",
        S,
        &["security", "cwe-311"],
        "An EKS cluster does not encrypt Kubernetes secrets with a KMS key",
        &["aws_eks_cluster"],
        &[(&["encryption_config"], Test::NoBlock)],
        "Secrets are not envelope-encrypted with a key you control",
    ),
    row(
        "aws-ecr-mutable-tags",
        S,
        &["security"],
        "An ECR repository lets tags be pushed again with other images",
        &["aws_ecr_repository"],
        &[(&["image_tag_mutability"], Test::NotOneOf(&["IMMUTABLE", "IMMUTABLE_WITH_EXCLUSION"]))],
        "a tag can be moved to a different image",
    ),
    row(
        "aws-ecr-scan-off",
        S,
        &["security"],
        "An ECR repository does not scan images when they are pushed",
        &["aws_ecr_repository"],
        &[(&["image_scanning_configuration", "scan_on_push"], Test::FalseOrMissing)],
        "pushed images are not scanned",
    ),
    row(
        "aws-lambda-url-public",
        R,
        &["security", "cwe-306"],
        "A Lambda function URL needs no authentication",
        &["aws_lambda_function_url"],
        &[(&["authorization_type"], Test::OneOf(&["NONE"]))],
        "anyone with the URL can invoke the function",
    ),
    row(
        "aws-cloudfront-allows-http",
        R,
        &["security", "cwe-319"],
        "A CloudFront distribution serves viewers over plain HTTP",
        &["aws_cloudfront_distribution"],
        &[(&["default_cache_behavior", "viewer_protocol_policy"], Test::OneOf(&["allow-all"]))],
        "viewers may use unencrypted HTTP",
    ),
    row(
        "aws-cloudfront-old-tls",
        R,
        &["security", "cwe-326"],
        "A CloudFront distribution accepts outdated TLS versions",
        &["aws_cloudfront_distribution"],
        &[(
            &["viewer_certificate", "minimum_protocol_version"],
            Test::OneOf(&["SSLv3", "TLSv1", "TLSv1_2016", "TLSv1.1_2016"]),
        )],
        "viewers may connect with an outdated protocol",
    ),
    row_unless(
        row(
            "aws-api-gateway-method-open",
            S,
            &["security", "cwe-306"],
            "An API Gateway method needs no authorization",
            &["aws_api_gateway_method"],
            &[(&["authorization"], Test::OneOf(&["NONE"]))],
            "anyone can call this method",
        ),
        preflight,
    ),
    // Google Cloud.
    row(
        "gcp-bucket-uniform-access-off",
        S,
        &["security"],
        "A Cloud Storage bucket uses object ACLs instead of uniform bucket-level access",
        &["google_storage_bucket"],
        &[(&["uniform_bucket_level_access"], Test::FalseOrMissing)],
        "access is controlled per object, which is easy to get wrong",
    ),
    row(
        "gcp-public-member",
        R,
        &["security", "cwe-284"],
        "A Cloud Storage bucket or BigQuery dataset grants access to all users",
        &[
            "google_storage_bucket_iam_member",
            "google_storage_bucket_iam_binding",
            "google_storage_bucket_access_control",
            "google_storage_bucket_acl",
            "google_storage_default_object_access_control",
            "google_bigquery_dataset_iam_member",
            "google_bigquery_dataset_iam_binding",
        ],
        &[
            (&["member"], Test::Mentions(&["allUsers", "allAuthenticatedUsers"])),
            (&["members"], Test::Mentions(&["allUsers", "allAuthenticatedUsers"])),
            (&["entity"], Test::Mentions(&["allUsers", "allAuthenticatedUsers"])),
            (&["role_entity"], Test::Mentions(&["allUsers", "allAuthenticatedUsers"])),
        ],
        "anyone on the internet, or any Google account, gets access",
    ),
    row(
        "gcp-primitive-role",
        R,
        &["security", "cwe-269"],
        "A project grants the basic Owner or Editor role",
        &["google_project_iam_member", "google_project_iam_binding"],
        &[(&["role"], Test::OneOf(&["roles/owner", "roles/editor"]))],
        "the basic role grants nearly every permission of the project",
    ),
    row(
        "gcp-sql-unencrypted-allowed",
        R,
        &["security", "cwe-319"],
        "A Cloud SQL instance accepts unencrypted connections",
        &["google_sql_database_instance"],
        &[
            (&["settings", "ip_configuration", "require_ssl"], Test::False),
            (
                &["settings", "ip_configuration", "ssl_mode"],
                Test::OneOf(&["ALLOW_UNENCRYPTED_AND_ENCRYPTED"]),
            ),
        ],
        "clients may connect without TLS",
    ),
    row(
        "gcp-sql-backups-off",
        R,
        &["maintainability"],
        "A Cloud SQL instance keeps no backups",
        &["google_sql_database_instance"],
        &[(&["settings", "backup_configuration", "enabled"], Test::False)],
        "backups are off",
    ),
    row(
        "gcp-serial-port-enabled",
        R,
        &["security"],
        "A Compute Engine instance enables its interactive serial console",
        &["google_compute_instance", "google_compute_instance_template", "google_compute_project_metadata"],
        &[(&["metadata"], Test::KeyTrue("serial-port-enable"))],
        "the serial console can be reached with SSH keys of the project",
    ),
    row(
        "gcp-os-login-off",
        S,
        &["security"],
        "A Compute Engine instance turns OS Login off",
        &["google_compute_instance", "google_compute_instance_template", "google_compute_project_metadata"],
        &[(&["metadata"], Test::KeyFalse("enable-oslogin"))],
        "SSH access is not tied to IAM",
    ),
    row(
        "gcp-ip-forwarding",
        S,
        &["security"],
        "A Compute Engine instance forwards packets for other addresses",
        &["google_compute_instance", "google_compute_instance_template"],
        &[(&["can_ip_forward"], Test::True)],
        "the instance can route traffic it does not own",
    ),
    row(
        "gcp-gke-legacy-abac",
        R,
        &["security", "cwe-284"],
        "A GKE cluster uses legacy attribute-based access control",
        &["google_container_cluster"],
        &[(&["enable_legacy_abac"], Test::True)],
        "legacy ABAC grants broad rights next to RBAC",
    ),
    row(
        "gcp-gke-basic-auth",
        R,
        &["security", "cwe-287"],
        "A GKE cluster accepts a static user name and password",
        &["google_container_cluster"],
        &[
            (&["master_auth", "username"], Test::NonEmpty),
            (&["master_auth", "client_certificate_config", "issue_client_certificate"], Test::True),
        ],
        "the cluster has a static credential that never expires",
    ),
    row(
        "gcp-gke-public-nodes",
        S,
        &["security"],
        "The nodes of a GKE cluster have public addresses",
        &["google_container_cluster"],
        &[(&["private_cluster_config", "enable_private_nodes"], Test::FalseOrMissing)],
        "nodes are reachable from the internet",
    ),
    row_unless(
        row(
            "gcp-gke-network-policy-off",
            S,
            &["security"],
            "A GKE cluster enforces no network policies",
            &["google_container_cluster"],
            &[(&["network_policy", "enabled"], Test::FalseOrMissing)],
            "every pod can reach every other pod",
        ),
        autopilot,
    ),
    row_unless(
        row(
            "gcp-kms-rotation-missing",
            S,
            &["security", "cwe-324"],
            "A Cloud KMS key has no rotation period",
            &["google_kms_crypto_key"],
            &[(&["rotation_period"], Test::Missing)],
            "the key is never rotated automatically",
        ),
        not_for_encryption,
    ),
    row(
        "password-in-resource",
        R,
        &["security", "cwe-259"],
        "A database password or secret value is written into the configuration",
        &[
            "google_sql_user",
            "aws_db_instance",
            "aws_rds_cluster",
            "aws_redshift_cluster",
            "aws_docdb_cluster",
            "azurerm_key_vault_secret",
            "azurerm_mssql_server",
            "azurerm_postgresql_flexible_server",
            "azurerm_mysql_flexible_server",
            "google_sql_database_instance",
            "google_secret_manager_secret_version",
        ],
        &[
            (&["password"], Test::Secret),
            (&["master_password"], Test::Secret),
            (&["value"], Test::Secret),
            (&["administrator_login_password"], Test::Secret),
            (&["administrator_password"], Test::Secret),
            (&["root_password"], Test::Secret),
            (&["secret_data"], Test::Secret),
        ],
        "the secret is stored in the repository and in the state",
    ),
    // Azure.
    row(
        "azure-storage-https-off",
        R,
        &["security", "cwe-319"],
        "A storage account accepts plain HTTP",
        &["azurerm_storage_account"],
        &[(&["enable_https_traffic_only"], Test::False), (&["https_traffic_only_enabled"], Test::False)],
        "data can travel unencrypted",
    ),
    row(
        "azure-storage-old-tls",
        R,
        &["security", "cwe-326"],
        "A storage account accepts TLS 1.0 or 1.1",
        &["azurerm_storage_account"],
        &[(&["min_tls_version"], Test::OneOf(&["TLS1_0", "TLS1_1"]))],
        "clients may connect with an outdated protocol",
    ),
    row(
        "azure-storage-public-blobs",
        R,
        &["security", "cwe-284"],
        "A storage account lets containers allow anonymous reads",
        &["azurerm_storage_account"],
        &[(&["allow_nested_items_to_be_public"], Test::True), (&["allow_blob_public_access"], Test::True)],
        "containers of the account may be made public",
    ),
    row(
        "azure-container-public",
        R,
        &["security", "cwe-284"],
        "A storage container can be read anonymously",
        &["azurerm_storage_container"],
        &[(&["container_access_type"], Test::OneOf(&["blob", "container"]))],
        "anyone can read the blobs of the container",
    ),
    row(
        "azure-storage-network-open",
        S,
        &["security"],
        "A storage account accepts connections from any network",
        &["azurerm_storage_account"],
        &[(&["network_rules", "default_action"], Test::OneOf(&["Allow"]))],
        "the default network rule allows all traffic",
    ),
    row(
        "azure-key-vault-purge-protection-off",
        S,
        &["security"],
        "A key vault can be purged before its retention period ends",
        &["azurerm_key_vault"],
        &[(&["purge_protection_enabled"], Test::FalseOrMissing)],
        "deleted keys and secrets can be purged at once",
    ),
    row(
        "azure-key-vault-network-open",
        S,
        &["security"],
        "A key vault accepts connections from any network",
        &["azurerm_key_vault"],
        &[(&["network_acls", "default_action"], Test::OneOf(&["Allow"]))],
        "the default network rule allows all traffic",
    ),
    row(
        "azure-aks-rbac-off",
        R,
        &["security", "cwe-284"],
        "An AKS cluster turns Kubernetes RBAC off",
        &["azurerm_kubernetes_cluster"],
        &[
            (&["role_based_access_control_enabled"], Test::False),
            (&["role_based_access_control", "enabled"], Test::False),
        ],
        "every authenticated user can do anything in the cluster",
    ),
    row(
        "azure-aks-local-accounts",
        S,
        &["security"],
        "An AKS cluster keeps its local accounts",
        &["azurerm_kubernetes_cluster"],
        &[(&["local_account_disabled"], Test::FalseOrMissing)],
        "a static admin credential bypasses Entra ID",
    ),
    row(
        "azure-app-https-off",
        R,
        &["security", "cwe-319"],
        "An App Service app accepts plain HTTP",
        WEB_APPS,
        &[(&["https_only"], Test::FalseOrMissing)],
        "the app serves traffic unencrypted",
    ),
    row(
        "azure-app-old-tls",
        R,
        &["security", "cwe-326"],
        "An App Service app accepts TLS 1.0 or 1.1",
        WEB_APPS,
        &[
            (&["site_config", "min_tls_version"], Test::OneOf(&["1.0", "1.1"])),
            (&["site_config", "minimum_tls_version"], Test::OneOf(&["1.0", "1.1"])),
        ],
        "clients may connect with an outdated protocol",
    ),
    row(
        "azure-app-ftp-allowed",
        R,
        &["security", "cwe-319"],
        "An App Service app accepts deployments over plain FTP",
        WEB_APPS,
        &[(&["site_config", "ftps_state"], Test::OneOf(&["AllAllowed"]))],
        "deployment credentials can travel unencrypted",
    ),
    row(
        "azure-sql-public",
        S,
        &["security"],
        "A database server accepts connections from public networks",
        &[
            "azurerm_mssql_server",
            "azurerm_sql_server",
            "azurerm_postgresql_server",
            "azurerm_mysql_server",
            "azurerm_postgresql_flexible_server",
            "azurerm_mysql_flexible_server",
        ],
        &[(&["public_network_access_enabled"], Test::True)],
        "the server is reachable from public networks",
    ),
    row(
        "azure-sql-old-tls",
        R,
        &["security", "cwe-326"],
        "A SQL server accepts TLS 1.0 or 1.1",
        &["azurerm_mssql_server"],
        &[(&["minimum_tls_version"], Test::OneOf(&["1.0", "1.1"]))],
        "clients may connect with an outdated protocol",
    ),
    row(
        "azure-database-ssl-off",
        R,
        &["security", "cwe-319"],
        "A PostgreSQL or MySQL server accepts unencrypted connections",
        &["azurerm_postgresql_server", "azurerm_mysql_server"],
        &[(&["ssl_enforcement_enabled"], Test::False)],
        "clients may connect without TLS",
    ),
    row(
        "azure-vm-password-login",
        R,
        &["security", "cwe-287"],
        "A Linux virtual machine accepts password logins",
        &["azurerm_linux_virtual_machine", "azurerm_linux_virtual_machine_scale_set"],
        &[(&["disable_password_authentication"], Test::False)],
        "SSH accepts passwords, which can be guessed",
    ),
    row(
        "azure-redis-plain-port",
        R,
        &["security", "cwe-319"],
        "An Azure Cache for Redis opens its port without TLS",
        &["azurerm_redis_cache"],
        &[(&["enable_non_ssl_port"], Test::True), (&["non_ssl_port_enabled"], Test::True)],
        "the cache accepts unencrypted connections",
    ),
];

/// The rule of one row.
struct SettingRule {
    setting: &'static Setting,
    info: RuleInfo,
}

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    SETTINGS
        .iter()
        .map(|setting| {
            let level = if setting.tier == Tier::Strict { Level::Note } else { Level::Warning };
            Box::new(SettingRule {
                setting,
                info: info(setting.id, setting.tier, level, setting.tags, setting.summary),
            }) as Box<dyn Rule>
        })
        .collect()
}

impl Rule for SettingRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Test inputs are not deployed, and are often wrong on purpose.
        if cx.in_test_file() {
            return;
        }
        let setting = self.setting;
        let mut found = Vec::new();
        for (block, kind, name) in resources(cx, setting.types) {
            if setting.unless.is_some_and(|unless| unless(block)) {
                continue;
            }
            if let Some((path, _)) = setting.checks.iter().find(|(path, test)| test.matches(block, path)) {
                found.push((at_attribute(block, path).id(), format!("`{kind}.{name}`: {}", setting.message)));
            }
        }
        report_all(cx, found);
    }
}

#[cfg(test)]
mod tests {
    use super::{SETTINGS, SettingRule, Test};
    use crate::pack_with;
    use crate::rules::info;
    use tx0_config::Level;

    /// A resource with the setting at `path` written as `value`, or left out for `None`.
    fn resource(kind: &str, path: &[&str], value: Option<&str>) -> String {
        let Some((last, blocks)) = path.split_last() else { return String::new() };
        let mut body = value.map_or(String::new(), |v| format!("{last} = {v}\n"));
        for block in blocks.iter().rev() {
            body = format!("{block} {{\n{body}}}\n");
        }
        format!("resource \"{kind}\" \"x\" {{\n{body}}}\n")
    }

    /// A value that makes `test` match, and one that does not, if there is one: `None`
    /// for no counterexample, `Some(None)` for one that leaves the setting out.
    #[allow(clippy::option_option)]
    fn values(test: Test) -> (Option<String>, Option<Option<String>>) {
        let quoted = |s: &str| Some(format!("\"{s}\""));
        match test {
            Test::True => (Some("true".into()), Some(Some("false".into()))),
            Test::False => (Some("false".into()), Some(Some("true".into()))),
            Test::FalseOrMissing => (None, Some(Some("true".into()))),
            Test::TrueOrMissing => (None, Some(Some("false".into()))),
            Test::Missing | Test::NoBlock => (None, None),
            Test::OneOf(options) => (quoted(options[0]), Some(quoted("other-value"))),
            Test::NotOneOf(options) => (quoted("other-value"), Some(quoted(options[0]))),
            Test::Mentions(words) => (quoted(words[0]), Some(quoted("user:someone@example.org"))),
            Test::NonEmpty => (quoted("admin"), Some(quoted(""))),
            Test::Secret => (quoted("s3cr3t-Pa55"), Some(quoted("CHANGE_ME"))),
            Test::KeyTrue(key) => (
                Some(format!("{{ \"{key}\" = \"true\" }}")),
                Some(Some(format!("{{ \"{key}\" = \"false\" }}"))),
            ),
            Test::KeyFalse(key) => (
                Some(format!("{{ \"{key}\" = \"false\" }}")),
                Some(Some(format!("{{ \"{key}\" = \"true\" }}"))),
            ),
        }
    }

    #[test]
    fn every_setting_finds_its_value_and_only_that() {
        for setting in SETTINGS {
            let rule = SettingRule {
                setting,
                info: info(setting.id, setting.tier, Level::Warning, setting.tags, setting.summary),
            };
            let pack = pack_with(Vec::new());
            for kind in setting.types {
                for (path, test) in setting.checks {
                    let (bad, good) = values(*test);
                    let text = resource(kind, path, bad.as_deref());
                    let found = tx0_rule::testing::run(&pack, &rule, &text).findings;
                    assert_eq!(found.len(), 1, "{} on:\n{text}", setting.id);
                    assert!(found[0].message.starts_with(&format!("`{kind}.x`: ")), "{}", found[0].message);
                    if let Some(good) = good {
                        let text = resource(kind, path, good.as_deref());
                        // Other checks of the row may still match a resource without them.
                        let others_missing = setting.checks.len() > 1;
                        let found = tx0_rule::testing::run(&pack, &rule, &text).findings;
                        assert!(found.is_empty() || others_missing, "{} on:\n{text}", setting.id);
                    }
                }
            }
        }
    }
}

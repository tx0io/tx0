//! One annotated example for each rule that is not a row of the settings table, whose rows
//! are tested from the table itself. Lines that must have a finding end with `# want
//! "text"`, which the shared checker reads in its form `// want "text"`.

use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};
use tx0_terraform_rules::{pack_with, rules};

fn example(name: &str, text: &str) {
    let text = text.replace("# want \"", "# // want \"");
    let rule: Box<dyn Rule> =
        rules().into_iter().find(|r| r.info().id == format!("tx0/terraform:{name}")).expect("rule exists");
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), &text);
    check_variants(&pack, rule.as_ref(), &text, VARIANTS);
}

const VARIANTS: &[Variant] = &[
    ("blocks before", |t| format!("locals {{\n  unrelated = 1\n}}\n\n{t}")),
    ("spaces around equals", |t| t.replace(" = ", "   =   ")),
    ("comment lines", |t| t.replace("\nresource", "\n// note\nresource")),
];

#[test]
fn open_network_rules() {
    example(
        "aws-open-admin-port",
        "resource \"aws_security_group\" \"web\" {\n  ingress { # want \"port 22 (SSH)\"\n    from_port   = 22\n    to_port     = 22\n    protocol    = \"tcp\"\n    cidr_blocks = [\"0.0.0.0/0\"]\n  }\n  ingress {\n    from_port   = 443\n    to_port     = 443\n    protocol    = \"tcp\"\n    cidr_blocks = [\"0.0.0.0/0\"]\n  }\n}\nresource \"aws_security_group_rule\" \"db\" { # want \"port 5432 (PostgreSQL)\"\n  type        = \"ingress\"\n  from_port   = 5432\n  to_port     = 5432\n  protocol    = \"tcp\"\n  cidr_blocks = [\"0.0.0.0/0\"]\n}\n",
    );
    example(
        "aws-open-all-ports",
        "resource \"aws_vpc_security_group_ingress_rule\" \"all\" { # want \"every port\"\n  cidr_ipv4   = \"0.0.0.0/0\"\n  ip_protocol = \"-1\"\n}\n",
    );
    example(
        "gcp-open-admin-port",
        "resource \"google_compute_firewall\" \"ssh\" {\n  source_ranges = [\"0.0.0.0/0\"]\n  allow { # want \"port 22 (SSH)\"\n    protocol = \"tcp\"\n    ports    = [\"22\", \"80\"]\n  }\n}\n",
    );
    example(
        "gcp-open-all-ports",
        "resource \"google_compute_firewall\" \"all\" {\n  source_ranges = [\"0.0.0.0/0\"]\n  allow { # want \"every port\"\n    protocol = \"all\"\n  }\n}\n",
    );
    example(
        "azure-open-admin-port",
        "resource \"azurerm_network_security_rule\" \"rdp\" { # want \"port 3389 (RDP)\"\n  direction                  = \"Inbound\"\n  access                     = \"Allow\"\n  source_address_prefix      = \"*\"\n  destination_port_range     = \"3389\"\n}\n",
    );
    example(
        "azure-open-all-ports",
        "resource \"azurerm_network_security_group\" \"g\" {\n  security_rule { # want \"every port\"\n    direction              = \"Inbound\"\n    access                 = \"Allow\"\n    source_address_prefix  = \"Internet\"\n    destination_port_range = \"*\"\n  }\n}\n",
    );
    example(
        "azure-database-firewall-open",
        "resource \"azurerm_mssql_firewall_rule\" \"all\" { # want \"every IPv4 address\"\n  start_ip_address = \"0.0.0.0\"\n  end_ip_address   = \"255.255.255.255\"\n}\nresource \"azurerm_mssql_firewall_rule\" \"azure\" {\n  start_ip_address = \"0.0.0.0\"\n  end_ip_address   = \"0.0.0.0\"\n}\n",
    );
}

#[test]
fn policies() {
    example(
        "aws-iam-admin-policy",
        "resource \"aws_iam_policy\" \"admin\" {\n  policy = jsonencode({ # want \"full administrator access\"\n    Version   = \"2012-10-17\"\n    Statement = [{ Effect = \"Allow\", Action = \"*\", Resource = \"*\" }]\n  })\n}\n",
    );
    example(
        "aws-iam-service-wildcard",
        "data \"aws_iam_policy_document\" \"s3\" {\n  statement { # want \"`s3:*` on every resource\"\n    actions   = [\"s3:*\"]\n    resources = [\"*\"]\n  }\n}\n",
    );
    example(
        "aws-iam-pass-role-any",
        "data \"aws_iam_policy_document\" \"p\" {\n  statement { # want \"`iam:PassRole` on every role\"\n    actions   = [\"iam:PassRole\"]\n    resources = [\"*\"]\n  }\n}\n",
    );
    example(
        "aws-iam-not-action-allow",
        "data \"aws_iam_policy_document\" \"p\" {\n  statement { # want \"everything except\"\n    not_actions = [\"iam:*\"]\n    resources   = [\"*\"]\n  }\n}\n",
    );
    // Policies written as JSON heredocs are read too.
    let rule = rules().into_iter().find(|r| r.info().id == "tx0/terraform:aws-iam-not-action-allow").unwrap();
    let text = "resource \"aws_iam_role_policy\" \"r\" {\n  policy = <<EOF\n{\"Statement\": [{\"Effect\": \"Allow\", \"NotAction\": \"iam:*\", \"Resource\": \"*\"}]}\nEOF\n}\n";
    assert_eq!(tx0_rule::testing::run(&pack_with(Vec::new()), rule.as_ref(), text).findings.len(), 1);
    example(
        "aws-policy-public-principal",
        "resource \"aws_s3_bucket_policy\" \"b\" {\n  policy = jsonencode({ # want \"grants access to anyone\"\n    Statement = [{ Effect = \"Allow\", Principal = \"*\", Action = \"s3:GetObject\", Resource = \"arn:aws:s3:::b/*\" }]\n  })\n}\n",
    );
}

#[test]
fn configuration() {
    example(
        "duplicate-attribute",
        "resource \"aws_s3_bucket\" \"b\" {\n  bucket = \"a\"\n  bucket = \"b\" # want \"`bucket` is set already\"\n}\n",
    );
    example(
        "duplicate-address",
        "variable \"region\" {}\nvariable \"region\" {} # want \"`variable.region` is declared twice\"\nresource \"aws_s3_bucket\" \"region\" {}\n",
    );
    example(
        "sensitive-variable-unmarked",
        "variable \"db_password\" { # want \"add `sensitive = true`\"\n  type = string\n}\nvariable \"api_token\" {\n  type      = string\n  sensitive = true\n}\nvariable \"password_length\" {}\n",
    );
    example(
        "variable-secret-default",
        "variable \"admin_password\" {\n  sensitive = true\n  default   = \"Tr0ub4dor3\" # want \"credential as its default\"\n}\n",
    );
    example(
        "sensitive-output-unmarked",
        "output \"db_password\" { # want \"add `sensitive = true`\"\n  value = aws_db_instance.db.password\n}\noutput \"db_endpoint\" {\n  value = aws_db_instance.db.endpoint\n}\n",
    );
    example(
        "provider-credentials",
        "provider \"aws\" {\n  region     = \"eu-west-1\"\n  secret_key = \"q8Zr2LmXv0TbN4wK7sJd1FhY\" # want \"`secret_key` of provider `aws`\"\n}\n",
    );
    example(
        "module-source-unpinned",
        "module \"a\" {\n  source = \"terraform-aws-modules/vpc/aws\" # want \"takes whatever\"\n}\nmodule \"b\" {\n  source  = \"terraform-aws-modules/vpc/aws\"\n  version = \"5.0.0\"\n}\nmodule \"c\" {\n  source = \"git::https://example.org/m.git?ref=v1.2.0\"\n}\nmodule \"d\" {\n  source = \"./local\"\n}\n",
    );
    example(
        "provider-version-unconstrained",
        "terraform {\n  required_providers {\n    aws = { # want \"no version constraint\"\n      source = \"hashicorp/aws\"\n    }\n    google = {\n      source  = \"hashicorp/google\"\n      version = \"~> 5.0\"\n    }\n  }\n}\n",
    );
    example(
        "aws-vpc-flow-logs-missing",
        "resource \"aws_vpc\" \"main\" { # want \"records no flow log\"\n  cidr_block = \"10.0.0.0/16\"\n}\n",
    );
    example(
        "aws-s3-access-logging-missing",
        "resource \"aws_s3_bucket\" \"data\" { # want \"logs no access\"\n  bucket = \"data\"\n}\nresource \"aws_s3_bucket\" \"logged\" {\n  logging {\n    target_bucket = \"logs\"\n  }\n}\n",
    );
}

#[test]
fn settings_that_do_not_apply() {
    // From real projects: an Autopilot cluster enforces network policies itself, and Cloud
    // KMS takes no rotation period for a signing key.
    example(
        "gcp-gke-network-policy-off",
        "resource \"google_container_cluster\" \"auto\" {\n  enable_autopilot = true\n}\nresource \"google_container_cluster\" \"std\" { # want \"every pod can reach every other pod\"\n  name = \"std\"\n}\n",
    );
    example(
        "gcp-kms-rotation-missing",
        "resource \"google_kms_crypto_key\" \"sign\" {\n  purpose = \"ASYMMETRIC_SIGN\"\n}\nresource \"google_kms_crypto_key\" \"data\" { # want \"never rotated automatically\"\n  purpose = \"ENCRYPT_DECRYPT\"\n}\n",
    );
}

#[test]
fn passwords_in_resources() {
    // R23-DC: the root password of a Cloud SQL instance and the data of a secret version
    // are secrets too; a placeholder to be filled in is not one.
    example(
        "password-in-resource",
        "resource \"google_sql_database_instance\" \"db\" {\n  root_password = \"hunter2-prod\" # want \"stored in the repository\"\n}\nresource \"google_secret_manager_secret_version\" \"v\" {\n  secret_data = \"tok-81f3a\" # want \"stored in the repository\"\n}\nresource \"google_sql_user\" \"u\" {\n  password = \"CHANGE_ME\"\n}\nresource \"aws_db_instance\" \"d\" {\n  password = \"<password>\"\n}\nresource \"google_sql_user\" \"r\" {\n  password = var.password\n}\n",
    );
}

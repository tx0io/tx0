//! The configuration itself: names given twice, which Terraform rejects; variables and
//! outputs that hold credentials without being marked sensitive, which puts them into plan
//! output and logs (CWE-532); credentials written into provider blocks (CWE-798); modules
//! and providers without versions, which change under a configuration (Terraform
//! documentation on module sources and version constraints); and the logs that the AWS
//! resources of a file never get.

use std::collections::BTreeMap;

use tx0_config::{Level, Tier};
use tx0_hcl::kind::BLOCK;

use super::{has_resource, report_all, resources, rule, secret_name, top_blocks};
use crate::syntax::{Block, Value};

pub(super) fn all() -> Vec<Box<dyn tx0_rule::Rule>> {
    vec![
        Box::new(DuplicateAttribute::new()),
        Box::new(DuplicateAddress::new()),
        Box::new(SensitiveVariableUnmarked::new()),
        Box::new(VariableSecretDefault::new()),
        Box::new(SensitiveOutputUnmarked::new()),
        Box::new(ProviderCredentials::new()),
        Box::new(ModuleSourceUnpinned::new()),
        Box::new(ProviderVersionUnconstrained::new()),
        Box::new(VpcFlowLogsMissing::new()),
        Box::new(BucketLoggingMissing::new()),
    ]
}

rule!(
    DuplicateAttribute,
    "duplicate-attribute",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A block sets the same attribute twice, which Terraform rejects",
    |cx| {
        let mut found = Vec::new();
        let blocks = std::iter::once(cx.tree().root()).chain(cx.nodes_of(BLOCK));
        for node in blocks {
            let mut seen: BTreeMap<String, ()> = BTreeMap::new();
            for (name, attribute) in Block(node).attributes() {
                if seen.insert(name.clone(), ()).is_some() {
                    found.push((attribute.id(), format!("`{name}` is set already in this block")));
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    DuplicateAddress,
    "duplicate-address",
    Tier::Default,
    Level::Error,
    &["bug"],
    "Two resources, data sources, modules, variables or outputs of a file have the same address",
    |cx| {
        let mut seen: BTreeMap<String, ()> = BTreeMap::new();
        let mut found = Vec::new();
        for keyword in ["resource", "data", "module", "variable", "output"] {
            for (block, labels) in top_blocks(cx, keyword) {
                if labels.is_empty() {
                    continue;
                }
                let address = format!("{keyword}.{}", labels.join("."));
                if seen.insert(address.clone(), ()).is_some() {
                    found.push((block.syntax().id(), format!("`{address}` is declared twice")));
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    SensitiveVariableUnmarked,
    "sensitive-variable-unmarked",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-532"],
    "A variable with a credential's name is not marked `sensitive`, so plans print its value",
    |cx| {
        let found = top_blocks(cx, "variable")
            .into_iter()
            .filter(|(block, labels)| {
                labels.first().is_some_and(|n| secret_name(n)) && !block.value("sensitive").is_true()
            })
            .filter(|(block, _)| {
                !matches!(block.value("type"), Value::Unknown)
                    || block.get("type").is_none_or(|t| t.text() == "string")
            })
            .map(|(block, labels)| {
                (
                    block.syntax().id(),
                    format!("variable `{}` holds a credential; add `sensitive = true`", labels[0]),
                )
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    VariableSecretDefault,
    "variable-secret-default",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-798"],
    "A variable with a credential's name has a default value written into the configuration",
    |cx| {
        let found = top_blocks(cx, "variable")
            .into_iter()
            .filter_map(|(block, labels)| {
                let name = labels.first()?;
                let default = block.value("default");
                let literal = default.as_str().is_some_and(|v| v.len() >= 4 && !v.contains("${"));
                (secret_name(name) && literal)
                    .then(|| {
                        block
                            .attribute("default")
                            .map(|a| (a.id(), format!("variable `{name}` has a credential as its default")))
                    })
                    .flatten()
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    SensitiveOutputUnmarked,
    "sensitive-output-unmarked",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-532"],
    "An output with a credential's name is not marked `sensitive`, so it is printed after each apply",
    |cx| {
        let found = top_blocks(cx, "output")
            .into_iter()
            .filter(|(block, labels)| {
                labels.first().is_some_and(|n| secret_name(n))
                    && !block.value("sensitive").is_true()
                    && block.get("value").is_some()
            })
            .map(|(block, labels)| {
                (
                    block.syntax().id(),
                    format!("output `{}` holds a credential; add `sensitive = true`", labels[0]),
                )
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    ProviderCredentials,
    "provider-credentials",
    Tier::Recommended,
    Level::Error,
    &["security", "cwe-798"],
    "A provider block has a credential written into it",
    |cx| {
        let mut found = Vec::new();
        for (block, labels) in top_blocks(cx, "provider") {
            let keys: &[&str] = match labels.first().map(String::as_str) {
                Some("aws") => &["secret_key", "access_key", "token"],
                Some("azurerm" | "azuread") => &["client_secret", "client_certificate_password"],
                Some("google" | "google-beta") => &["credentials", "access_token"],
                Some(_) => &["password", "token", "api_key", "secret_key", "client_secret"],
                None => &[],
            };
            for key in keys {
                if let Some(value) =
                    block.value(key).as_str().filter(|v| v.len() >= 8 && !v.starts_with("file("))
                {
                    let _ = value;
                    if let Some(attribute) = block.attribute(key) {
                        found.push((attribute.id(), format!("`{key}` of provider `{}` is a credential in the configuration; use the environment or a profile", labels[0])));
                    }
                }
            }
        }
        report_all(cx, found);
    }
);

/// Whether a module source names a version: a local path, a git reference, or a registry
/// module whose block has a `version`.
fn pinned(source: &str, block: Block<'_>) -> bool {
    if source.starts_with("./") || source.starts_with("../") || source.starts_with('/') {
        return true;
    }
    let remote = source.starts_with("git::")
        || source.starts_with("git@")
        || source.starts_with("github.com/")
        || source.starts_with("bitbucket.org/")
        || source.starts_with("hg::");
    if remote {
        return source.contains("?ref=") || source.contains("&ref=");
    }
    if source.contains("::") || source.starts_with("http") {
        // Archives over HTTP or from buckets name their version in the file name.
        return true;
    }
    block.get("version").is_some()
}

rule!(
    ModuleSourceUnpinned,
    "module-source-unpinned",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-829"],
    "A module comes from a registry or repository without a version, so it changes under the configuration",
    |cx| {
        let found = top_blocks(cx, "module")
            .into_iter()
            .filter_map(|(block, labels)| {
                let source = block.value("source");
                let text = source.as_str()?;
                (!pinned(text, block))
                    .then(|| {
                        block.attribute("source").map(|a| {
                            (
                                a.id(),
                                format!(
                                    "module `{}` takes whatever `{text}` holds at the next init",
                                    labels.first().map_or("", String::as_str)
                                ),
                            )
                        })
                    })
                    .flatten()
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    ProviderVersionUnconstrained,
    "provider-version-unconstrained",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A required provider has no version constraint",
    |cx| {
        let mut found = Vec::new();
        for (terraform, _) in top_blocks(cx, "terraform") {
            for providers in terraform.blocks("required_providers") {
                for (name, attribute) in providers.attributes() {
                    let value = providers.value(&name);
                    if matches!(value, Value::Object(_)) && value.get("version").is_none() {
                        found.push((
                            attribute.id(),
                            format!(
                                "provider `{name}` has no version constraint, so any release may be installed"
                            ),
                        ));
                    }
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    VpcFlowLogsMissing,
    "aws-vpc-flow-logs-missing",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-778"],
    "A file creates a VPC and no flow log",
    |cx| {
        if has_resource(cx, "aws_flow_log") {
            return;
        }
        let found = resources(cx, &["aws_vpc"])
            .into_iter()
            .map(|(block, kind, name)| (block.syntax().id(), format!("`{kind}.{name}` records no flow log")))
            .collect();
        report_all(cx, found);
    }
);

rule!(
    BucketLoggingMissing,
    "aws-s3-access-logging-missing",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-778"],
    "An S3 bucket has no access logging in the file that creates it",
    |cx| {
        if has_resource(cx, "aws_s3_bucket_logging") {
            return;
        }
        let found = resources(cx, &["aws_s3_bucket"])
            .into_iter()
            .filter(|(block, _, _)| block.block("logging").is_none())
            .map(|(block, kind, name)| {
                (block.syntax().id(), format!("`{kind}.{name}` logs no access to its objects"))
            })
            .collect();
        report_all(cx, found);
    }
);

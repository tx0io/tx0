use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::NEW_EXPR;

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// Data at rest that is not encrypted can be read by anyone who gets hold of the disks,
/// snapshots or backups. AWS encrypts these resources at little cost when asked to.
///
/// Reported are, in files that use the CDK, `Volume` and `CfnVolume` and EFS `FileSystem`
/// and `CfnFileSystem` with `encrypted: false`, RDS `DatabaseInstance`, `DatabaseCluster`,
/// `CfnDBInstance` and `CfnDBCluster` with `storageEncrypted: false`, and `OpenSearch`
/// `Domain` and `CfnDomain` whose encryption at rest is `enabled: false`.
pub(crate) struct UnencryptedCloudStorage(RuleInfo);

impl UnencryptedCloudStorage {
    pub(crate) fn new() -> Self {
        Self(info(
            "unencrypted-cloud-storage",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-311"],
            "a block volume, file system, database or search domain is defined with encryption at rest turned off",
        ))
    }
}

impl Default for UnencryptedCloudStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnencryptedCloudStorage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("aws-cdk") {
            return;
        }
        let off = |v: Option<tx0_syntax::SyntaxNode<'_>>| {
            v.is_some_and(|v| constant(v) == Some(Constant::Bool(false)))
        };
        for construct in cx.nodes_of(NEW_EXPR) {
            let Some(name) = crate::syntax::callee_name(construct) else { continue };
            let Some(props) = calls::args(construct).get(2).copied() else { continue };
            let unencrypted = match name {
                "Volume" | "CfnVolume" | "FileSystem" | "CfnFileSystem" => {
                    off(calls::property(props, "encrypted"))
                }
                "DatabaseInstance"
                | "DatabaseCluster"
                | "CfnDBInstance"
                | "CfnDBCluster"
                | "DatabaseInstanceFromSnapshot" => off(calls::property(props, "storageEncrypted")),
                "Domain" | "CfnDomain" => {
                    let options = calls::property(props, "encryptionAtRest")
                        .or_else(|| calls::property(props, "encryptionAtRestOptions"));
                    off(options.and_then(|o| calls::property(o, "enabled")))
                }
                _ => continue,
            };
            if unencrypted {
                cx.report(construct, "this resource stores its data without encryption at rest").emit();
            }
        }
    }
}

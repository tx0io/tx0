//! The rules of the Terraform pack.
//!
//! Most rules check one setting of one kind of resource, and are rows of [`settings`]. The
//! rest look at more than one setting or resource at once: network rules open to the
//! internet, IAM policy documents, public members, and the structure of the configuration
//! (see [`network`], [`iam`] and [`config`]).
//!
//! The settings follow the documentation of the AWS, Google Cloud and Azure providers and
//! the security guidance of the three clouds (encryption at rest and in transit, public
//! access, logging, least privilege); CWE names the weakness where one fits.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Block, File};

mod config;
mod iam;
mod network;
mod settings;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    rules.extend(settings::all());
    rules.extend(network::all());
    rules.extend(iam::all());
    rules.extend(config::all());
    rules
}

fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/terraform:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

/// The resources of the file whose type is one of `types`, with their type and name.
pub(crate) fn resources<'a>(cx: &Context<'a>, types: &[&str]) -> Vec<(Block<'a>, String, String)> {
    let file = cx.shared(File::new);
    file.blocks
        .iter()
        .filter(|b| b.keyword == "resource" && b.labels.len() >= 2 && types.contains(&b.labels[0].as_str()))
        .map(|b| (Block(cx.tree().node(b.id)), b.labels[0].clone(), b.labels[1].clone()))
        .collect()
}

/// The top-level blocks of a keyword, such as `variable` or `module`, with their labels.
pub(crate) fn top_blocks<'a>(cx: &Context<'a>, keyword: &str) -> Vec<(Block<'a>, Vec<String>)> {
    let file = cx.shared(File::new);
    file.blocks
        .iter()
        .filter(|b| b.keyword == keyword)
        .map(|b| (Block(cx.tree().node(b.id)), b.labels.clone()))
        .collect()
}

/// Whether the file has a resource of a type.
pub(crate) fn has_resource(cx: &Context<'_>, kind: &str) -> bool {
    cx.shared(File::new)
        .blocks
        .iter()
        .any(|b| b.keyword == "resource" && b.labels.first().is_some_and(|l| l == kind))
}

pub(crate) fn report_all(cx: &mut Context<'_>, found: Vec<(tx0_syntax::NodeId, String)>) {
    for (id, message) in found {
        let node = cx.tree().node(id);
        cx.report(node, message).emit();
    }
}

/// Where to report about an attribute of a block: the attribute, or the block's header.
pub(crate) fn at_attribute<'a>(block: Block<'a>, path: &[&'a str]) -> SyntaxNode<'a> {
    let Some((last, blocks)) = path.split_last() else { return block.syntax() };
    let mut current = block;
    for key in blocks {
        match current.block(key) {
            Some(inner) => current = inner,
            None => return current.syntax(),
        }
    }
    current.attribute(last).unwrap_or_else(|| current.syntax())
}

/// Declares a rule struct whose check is a function of the context.
macro_rules! rule {
    ($name:ident, $id:literal, $tier:expr, $level:expr, $tags:expr, $summary:literal, $check:expr) => {
        pub(crate) struct $name(tx0_config::RuleInfo);

        impl $name {
            pub(crate) fn new() -> Self {
                Self(super::info($id, $tier, $level, $tags, $summary))
            }
        }

        impl tx0_rule::Rule for $name {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                // Test inputs are not deployed, and are often wrong on purpose.
                if cx.in_test_file() {
                    return;
                }
                let check: fn(&mut tx0_rule::Context<'_>) = $check;
                check(cx);
            }
        }
    };
}
pub(crate) use rule;

/// Whether a name says it holds a credential.
pub(crate) fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let parts: Vec<&str> =
        lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let Some(last) = parts.last() else { return false };
    let before = parts.len().checked_sub(2).map(|i| parts[i]);
    let excluded = parts.iter().any(|p| {
        matches!(
            *p,
            "file"
                | "path"
                | "name"
                | "id"
                | "arn"
                | "length"
                | "type"
                | "version"
                | "public"
                | "enabled"
                | "policy"
                | "rotation"
                | "ttl"
                | "count"
                | "secretsmanager"
                | "ssm"
                | "kms"
                | "vault"
        )
    });
    !excluded
        && (matches!(*last, "password" | "passwd" | "secret" | "token" | "apikey" | "passphrase")
            || (*last == "key"
                && matches!(
                    before,
                    Some(
                        "api"
                            | "secret"
                            | "private"
                            | "access"
                            | "auth"
                            | "encryption"
                            | "signing"
                            | "master"
                            | "account"
                    )
                )))
}

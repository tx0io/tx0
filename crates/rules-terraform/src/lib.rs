//! The Terraform pack: rules for AWS, Google Cloud and Azure resources.
//!
//! Files are parsed as HCL; the rules read the blocks of resources and their attributes,
//! as far as they are written as literals. A value that comes from a variable or another
//! resource is unknown to the rules, which then stay silent; so are settings that other
//! files of the module could change, except in rules of the strict tier.

// Rules name many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use tx0_hcl::kind::{BLOCK, IDENT, STRING};
use tx0_rule::LanguagePack;
use tx0_syntax::SyntaxNode;

mod rules;
mod syntax;

pub use rules::all as rules;

/// The Terraform pack with all its rules.
#[must_use]
pub fn pack() -> LanguagePack {
    pack_with(tx0_rule::Rules::lazy(rules::all))
}

/// The pack with only the given rules, for tests.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &tx0_hcl::HCL,
        extensions: &["tf", "tfvars", "hcl"],
        parse: tx0_hcl::parse,
        symbol,
        symbol_path: None,
        comment_body,
        skips,
        tests: tx0_rule::in_test_directory,
        generated: |_| false,
        imports: None,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
    }
}

/// The address of the top-level block around a node: `aws_s3_bucket.logs`, `module.vpc`,
/// `variable.region`.
fn symbol(node: SyntaxNode<'_>) -> String {
    let Some(top) = std::iter::once(node).chain(node.ancestors()).filter(|n| n.kind() == BLOCK).last() else {
        return String::new();
    };
    let mut parts: Vec<String> = top
        .child_tokens()
        .take_while(|t| t.kind() == IDENT || t.kind() == STRING)
        .map(|t| String::from_utf8_lossy(t.text()).trim_matches('"').to_owned())
        .collect();
    if parts.first().is_some_and(|k| k == "resource") {
        parts.remove(0);
    }
    parts.join(".")
}

fn comment_body(comment: &str) -> &str {
    comment
        .strip_prefix("//")
        .or_else(|| comment.strip_prefix('#'))
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
}

/// Directories of modules and providers that `terraform init` downloads.
fn skips(path: &str) -> bool {
    path.split('/').any(|part| matches!(part, ".terraform" | ".terragrunt-cache" | "node_modules"))
}

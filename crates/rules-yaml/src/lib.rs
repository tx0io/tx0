//! The YAML pack: rules for Kubernetes manifests, GitHub Actions workflows and Compose files.
//!
//! Every `.yml` and `.yaml` file is parsed; what a document is decides which rules look at
//! it (see [`syntax::Documents`]): a Kubernetes object has `apiVersion` and `kind`, a
//! workflow lives under `.github/workflows/` and has `jobs`, an action is an `action.yml`
//! with `runs`, and a Compose file has `services` with images or builds. Documents with the
//! template syntax of Helm and similar tools are left alone, since they are not YAML until
//! rendered.

// Rules name many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use tx0_rule::LanguagePack;
use tx0_syntax::SyntaxNode;
use tx0_yaml::kind::{KEY, MAPPING_ENTRY};

mod rules;
mod syntax;

pub use rules::all as rules;
pub use rules::json as json_rules;

/// The YAML pack with all its rules.
#[must_use]
pub fn pack() -> LanguagePack {
    pack_with(tx0_rule::Rules::lazy(rules::all))
}

/// The pack with only the given rules, for tests.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &tx0_yaml::YAML,
        extensions: &["yml", "yaml"],
        parse: tx0_yaml::parse,
        symbol,
        symbol_path: Some(SYMBOL),
        comments: tx0_rule::comments::HASH,
        skips,
        tests: tx0_rule::in_test_directory,
        generated: |_| false,
        imports: None,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
        templated: Some(syntax::template_syntax),
    }
}

/// The JSON pack with all its rules.
#[must_use]
pub fn json_pack() -> LanguagePack {
    json_pack_with(tx0_rule::Rules::lazy(rules::json))
}

/// The JSON pack with only the given rules, for tests. JSON is read with the YAML parser,
/// and has no comments, so findings in it are suppressed in `tx0.toml` only.
#[must_use]
pub fn json_pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &tx0_yaml::JSON,
        extensions: &["json"],
        parse: tx0_yaml::parse_json,
        symbol,
        symbol_path: Some(SYMBOL),
        comments: tx0_rule::comments::NONE,
        skips: json_skips,
        tests: tx0_rule::in_test_directory,
        generated: |_| false,
        imports: None,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
        templated: None,
    }
}

/// Directories of installed packages, and lock files, which are JSON written by tools.
fn json_skips(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.split('/').any(|part| matches!(part, "node_modules" | ".venv" | "vendor"))
        || matches!(
            name,
            "package-lock.json" | "npm-shrinkwrap.json" | "packages.lock.json" | "composer.lock"
        )
}

/// The keys of the mapping entries around a node, outermost first, joined with dots:
/// `spec.template.spec.containers`.
fn symbol(node: SyntaxNode<'_>) -> String {
    SYMBOL.of(node)
}

/// The symbol of [`symbol`] as a path, for findings to share its walks.
const SYMBOL: tx0_rule::SymbolPath = tx0_rule::SymbolPath { name: entry_key, separator: "." };

/// The key of a mapping entry.
fn entry_key(node: SyntaxNode<'_>) -> Option<String> {
    if node.kind() != MAPPING_ENTRY {
        return None;
    }
    node.child(KEY).map(|key| String::from_utf8_lossy(key.text()).trim().to_owned())
}

/// Directories of installed packages, and lock files, which are YAML written by tools.
fn skips(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.split('/').any(|part| matches!(part, "node_modules" | ".venv" | "vendor"))
        || matches!(name, "pnpm-lock.yaml" | "yarn.lock" | "Chart.lock" | "pubspec.lock")
}

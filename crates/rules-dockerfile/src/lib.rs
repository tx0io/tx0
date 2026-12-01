//! The Dockerfile pack: parsing and rules for container image builds.
//!
//! The rules read one Dockerfile at a time: its stages, base images, the users the image
//! runs as, and the commands of its RUN instructions, split into simple commands (see
//! [`syntax`]). Files with the template syntax of another tool are left to their generated
//! output.

// Rules name many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use tx0_rule::LanguagePack;
use tx0_syntax::SyntaxNode;

mod rules;
mod syntax;

pub use rules::all as rules;

/// The Dockerfile pack with all its rules.
#[must_use]
pub fn pack() -> LanguagePack {
    pack_with(tx0_rule::Rules::lazy(rules::all))
}

/// The pack with only the given rules, for tests.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &tx0_dockerfile::DOCKERFILE_LANGUAGE,
        extensions: &["dockerfile", "containerfile", "Dockerfile", "Containerfile"],
        parse: tx0_dockerfile::parse,
        symbol,
        symbol_path: None,
        comments: tx0_rule::comments::HASH,
        skips,
        tests: tx0_rule::in_test_directory,
        generated: |_| false,
        imports: None,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
        templated: None,
    }
}

/// The stage of a build around a node, by its name or its number: `build`, `stage 2`.
fn symbol(node: SyntaxNode<'_>) -> String {
    let tree = node.tree();
    let mut stage = None;
    for (index, from) in
        tree.root().children().filter(|n| n.kind() == tx0_dockerfile::kind::FROM_INSTR).enumerate()
    {
        if from.id() > node.id() {
            break;
        }
        let alias = from
            .child(tx0_dockerfile::kind::ALIAS)
            .and_then(|a| a.child_tokens().nth(1))
            .map(|t| String::from_utf8_lossy(t.text()).into_owned());
        stage = Some(alias.unwrap_or_else(|| format!("stage {index}")));
    }
    stage.unwrap_or_default()
}

/// Templates that other tools turn into Dockerfiles, and documentation about Dockerfiles.
fn skips(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let in_dependencies = path.split('/').any(|part| part == "node_modules");
    in_dependencies
        || [
            ".j2",
            ".jinja",
            ".jinja2",
            ".tmpl",
            ".tpl",
            ".template",
            ".erb",
            ".in",
            ".md",
            ".txt",
            ".mustache",
            ".hbs",
            ".ejs",
            ".sh",
            ".py",
            ".rs",
            ".go",
            ".json",
            ".yml",
            ".yaml",
            ".bak",
            ".orig",
            ".swp",
            ".dockerignore",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::{pack, skips};

    #[test]
    fn dockerfiles_by_name() {
        let pack = pack();
        for path in
            ["Dockerfile", "a/Dockerfile.prod", "build/app.Dockerfile", "Containerfile", "x/dockerfile"]
        {
            assert!(pack.handles(path), "{path}");
        }
        for path in [
            "Dockerfile.j2",
            "docs/Dockerfile.md",
            "Dockerfile.dockerignore",
            "Dockerfiles/readme",
            "dockerfile.go",
        ] {
            assert!(!pack.handles(path), "{path}");
        }
        assert!(skips("a/Dockerfile.tmpl"));
    }
}

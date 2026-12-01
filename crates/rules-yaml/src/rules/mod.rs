//! The rules of the YAML pack, by family: YAML itself, Kubernetes objects, GitHub Actions
//! workflows and actions, Compose files and Spring Boot configuration.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::syntax::{Documents, Kind, Node, inner};

mod actions;
mod compose;
mod json;
mod kubernetes;
mod spring;
mod yaml;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    rules.extend(yaml::all());
    rules.extend(kubernetes::all());
    rules.extend(actions::all());
    rules.extend(compose::all());
    rules.extend(spring::all());
    rules
}

/// Every rule of the JSON pack.
#[must_use]
pub fn json() -> Vec<Box<dyn Rule>> {
    json::all()
}

fn info(id: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/{id}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

/// The top-level mappings of the documents of a kind. Templated files count only for
/// workflows and actions, whose `${{ }}` expressions are part of the format.
pub(crate) fn documents<'a>(cx: &Context<'a>, kind: Kind) -> Vec<Node<'a>> {
    let path = cx.path();
    let documents = cx.shared(|tree| Documents::new(tree, path));
    if documents.templated && matches!(kind, Kind::Kubernetes | Kind::Compose | Kind::Other) {
        return Vec::new();
    }
    documents
        .documents
        .iter()
        .filter(|(_, k)| *k == kind)
        .filter_map(|(id, _)| inner(cx.tree().node(*id)))
        .collect()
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

/// Whether a variable's name says it holds a credential.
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
                | "dir"
                | "url"
                | "name"
                | "id"
                | "user"
                | "username"
                | "length"
                | "type"
                | "env"
                | "version"
                | "public"
                | "ref"
                | "arn"
                | "location"
                | "mount"
        )
    });
    !excluded
        && (matches!(
            *last,
            "password" | "passwd" | "secret" | "token" | "apikey" | "passphrase" | "credentials"
        ) || (*last == "key"
            && matches!(
                before,
                Some("api" | "secret" | "private" | "access" | "auth" | "encryption" | "signing" | "master")
            )))
}

/// Whether a value written for a credential is a literal rather than a reference or a
/// stand-in.
pub(crate) fn literal_secret(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    value.len() >= 4
        && !value.starts_with('$')
        && !value.contains("${")
        && !value.contains("{{")
        && !value.starts_with('<')
        && ![
            "changeme",
            "change-me",
            "change_me",
            "secret",
            "password",
            "none",
            "null",
            "true",
            "false",
            "xxx",
            "example",
            "placeholder",
            "your",
            "redacted",
            "dummy",
            "test",
            "insert",
        ]
        .iter()
        .any(|w| lower.contains(w))
}

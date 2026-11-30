use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// A dependency declared as `"com.example:lib:2.+"` or `"latest.release"` resolves to
/// whatever version the repository offers on the day of the build. Two builds of the same
/// commit can then differ, a release can break without a change in the project, and a
/// compromised or careless upload is picked up by itself. A fixed version, updated on
/// purpose, keeps builds reproducible.
///
/// Reported for coordinates and versions that end in `+` or are `latest.*`, in the
/// `dependencies`, `constraints` and `plugins` blocks of a build script or a plugin that
/// configures one.
pub(crate) struct DynamicDependencyVersion(RuleInfo);

impl DynamicDependencyVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "dynamic-dependency-version",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-1357"],
            "a dependency version ends in `+` or is `latest`, so each build may resolve a different one",
        ))
    }
}

impl Default for DynamicDependencyVersion {
    fn default() -> Self {
        Self::new()
    }
}

const BLOCKS: &[&str] = &["dependencies", "constraints", "plugins", "buildscript"];

impl Rule for DynamicDependencyVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("dependencies") && !cx.text_has("plugins") {
            return;
        }
        if !cx.text_has("+\"") && !cx.text_has("latest.") {
            return;
        }
        for node in cx.nodes_of(STRING_TEMPLATE) {
            let Some(value) = string_value(node) else { continue };
            let Some(version) = version_in(node, value) else { continue };
            if !dynamic(version) || !in_build_block(node) {
                continue;
            }
            cx.report(node, format!("the version `{version}` changes with what the repository offers"))
                .note("pin a fixed version, and update it on purpose")
                .emit();
        }
    }
}

/// The version a string gives: the third part of `group:name:version`, or the whole string
/// where it stands as a version.
fn version_in<'a>(node: SyntaxNode<'_>, value: &'a str) -> Option<&'a str> {
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() >= 3 && parts[..2].iter().all(|p| !p.is_empty() && p.chars().all(coordinate_char)) {
        return Some(parts[2].split('@').next().unwrap_or(parts[2]));
    }
    version_position(node).then_some(value)
}

fn coordinate_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')
}

/// Whether a string stands where a version is given: after the infix `version`, as the
/// argument of `version`, `require`, `prefer` or `strictly`, or as a named `version`.
fn version_position(node: SyntaxNode<'_>) -> bool {
    if node
        .first_token()
        .and_then(tx0_syntax::SyntaxToken::prev_token)
        .is_some_and(|t| token_text(t) == "version")
    {
        return true;
    }
    let Some(arg) = node.parent().filter(|p| p.kind() == ARG) else { return false };
    if arg.first_token().is_some_and(|t| token_text(t) == "version") && arg.child_token(EQ).is_some() {
        return true;
    }
    arg.ancestors()
        .find(|a| a.kind() == CALL_EXPR)
        .and_then(Call::of)
        .and_then(Call::name)
        .is_some_and(|n| matches!(n, "version" | "require" | "prefer" | "strictly"))
}

fn dynamic(version: &str) -> bool {
    version.ends_with('+') || version.starts_with("latest.")
}

/// Whether a node is in the lambda of a `dependencies`, `constraints` or `plugins` call.
fn in_build_block(node: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .filter(|a| a.kind() == LAMBDA_EXPR)
        .filter_map(call_of_lambda)
        .any(|c| c.name().is_some_and(|n| BLOCKS.contains(&n)))
}

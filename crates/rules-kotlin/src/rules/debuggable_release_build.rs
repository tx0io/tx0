use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `buildTypes { release { isDebuggable = true } }` in a Gradle build script marks the
/// published app as debuggable: anyone with the device can attach a debugger, read its
/// memory and files and run code as the app (CWE-489). The manifest attribute does the same
/// and is reported there; this is the form that Gradle builds use.
///
/// Reported is `isDebuggable = true`, or `isJniDebuggable = true`, in the block of the
/// `release` build type: `release { }`, `getByName("release") { }` or `named("release") { }`,
/// outside directories of samples and demos.
pub(crate) struct DebuggableReleaseBuild(RuleInfo);

impl DebuggableReleaseBuild {
    pub(crate) fn new() -> Self {
        Self(info(
            "debuggable-release-build",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-489"],
            "the release build type of an Android app is made debuggable",
        ))
    }
}

impl Default for DebuggableReleaseBuild {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DebuggableReleaseBuild {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        if !path.ends_with(".gradle.kts") || !cx.text_has("ebuggable") || path.split('/').any(showcase) {
            return;
        }
        let mut found = Vec::new();
        for node in cx.nodes_of(ASSIGNMENT) {
            let Some((target, value)) = operands(node) else { continue };
            if !matches!(text(target), "isDebuggable" | "isJniDebuggable") || !is_literal(value, &[TRUE_KW]) {
                continue;
            }
            if in_release(node) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the release build is debuggable")
                .note("keep debugging to the debug build type")
                .emit();
        }
    }
}

/// Whether a directory holds samples or demos, whose builds are tried by hand.
fn showcase(dir: &str) -> bool {
    dir.to_ascii_lowercase()
        .split(['-', '_', '.'])
        .any(|w| matches!(w, "sample" | "samples" | "example" | "examples" | "demo" | "demos"))
}

/// Whether a node is in the block of the `release` build type.
fn in_release(node: SyntaxNode<'_>) -> bool {
    node.ancestors().filter(|a| a.kind() == LAMBDA_EXPR).filter_map(call_of_lambda).any(|call| {
        match call.name() {
            Some("release") => true,
            Some("getByName" | "named" | "maybeCreate" | "create") => {
                call.args().first().is_some_and(|a| text(*a).trim_matches('"') == "release")
            }
            _ => false,
        }
    })
}

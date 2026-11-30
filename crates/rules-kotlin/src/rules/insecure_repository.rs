use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// A repository reached over `http://` hands out the libraries and plugins of the build
/// without encryption or authentication of the server. Anyone on the network path, a
/// public hotspot or a proxy, can replace a downloaded artifact with one that runs code in
/// the build and ships in the product. `allowInsecureProtocol = true` exists only to permit
/// exactly that.
///
/// Reported for `http://` addresses in `maven` and `ivy` repositories of a `repositories`
/// block, and for `allowInsecureProtocol` set to `true`, which also covers remote build
/// caches. Addresses of the local machine are left alone.
pub(crate) struct InsecureRepository(RuleInfo);

impl InsecureRepository {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-build-repository",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-494", "cwe-319"],
            "a build repository or cache is reached over plain HTTP, so what it hands out can be replaced on the way",
        ))
    }
}

impl Default for InsecureRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsecureRepository {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("repositories") && !cx.text_has("InsecureProtocol") {
            return;
        }
        if cx.text_has("http://") {
            for node in cx.nodes_of(STRING_TEMPLATE) {
                let Some(first) = node.first_token() else { continue };
                if first.kind() != STRING_LITERAL && first.kind() != STRING_START {
                    continue;
                }
                let written = text(node).trim_start_matches('"');
                let Some(rest) = written.strip_prefix("http://") else { continue };
                if local(rest) || !in_repository(node) {
                    continue;
                }
                cx.report(node, "the repository is reached over plain HTTP")
                    .note("use the `https://` address of the repository")
                    .emit();
            }
        }
        for node in cx.nodes_of(ASSIGNMENT) {
            let Some((target, value)) = operands(node) else { continue };
            let Some(last) = target.last_token() else { continue };
            if matches!(token_text(last), "allowInsecureProtocol" | "isAllowInsecureProtocol")
                && is_literal(value, &[TRUE_KW])
            {
                cx.report(node, "plain HTTP is allowed for this repository or build cache")
                    .note("use the `https://` address and drop `allowInsecureProtocol`")
                    .emit();
            }
        }
        for call in calls_named(cx, &["setAllowInsecureProtocol", "allowInsecureProtocol"]) {
            if call.args().first().is_some_and(|a| is_literal(*a, &[TRUE_KW])) {
                cx.report(call.node, "plain HTTP is allowed for this repository or build cache")
                    .note("use the `https://` address and drop `allowInsecureProtocol`")
                    .emit();
            }
        }
    }
}

/// Whether the address after `http://` is on the local machine.
fn local(rest: &str) -> bool {
    let host = rest.split(['/', ':']).next().unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1" | "0.0.0.0" | "[") || rest.starts_with("[::1]")
}

/// Whether a string is given to a `maven` or `ivy` repository in a `repositories` block.
fn in_repository(node: SyntaxNode<'_>) -> bool {
    let mut repository = false;
    for ancestor in node.ancestors() {
        if ancestor.kind() != CALL_EXPR {
            continue;
        }
        match Call::of(ancestor).and_then(Call::name) {
            Some("maven" | "ivy") => repository = true,
            Some("repositories") => return repository,
            _ => {}
        }
    }
    false
}

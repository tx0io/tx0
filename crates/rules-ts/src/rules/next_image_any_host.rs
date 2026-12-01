use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARRAY_EXPR, OBJECT_EXPR, PROPERTY};

use super::{calls, info};
use crate::syntax::unparen;

/// `images: { remotePatterns: [{ protocol: "https", hostname: "**" }] }` in a Next.js
/// configuration lets the image optimizer of the site fetch and resize images from any
/// host on request. Anyone can then use the server to download from addresses they
/// choose, at the site's cost and from its network (CWE-918).
///
/// Reported are entries of `remotePatterns` in an `images` object whose `hostname` is `**`
/// or `*`, or that have no `hostname`, in a file named `next.config` with any script
/// extension.
pub(crate) struct NextImageAnyHost(RuleInfo);

impl NextImageAnyHost {
    pub(crate) fn new() -> Self {
        Self(info(
            "next-image-any-host",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-918"],
            "the Next.js image optimizer may fetch images from any host",
        ))
    }
}

impl Default for NextImageAnyHost {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a path names a Next.js configuration file.
pub(super) fn next_config(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_prefix("next.config.").is_some_and(|ext| matches!(ext, "js" | "mjs" | "cjs" | "ts" | "mts"))
}

/// The `images` object literals of a file.
pub(super) fn images_objects<'a>(cx: &Context<'a>) -> Vec<SyntaxNode<'a>> {
    cx.nodes_of(PROPERTY)
        .filter(|p| calls::property_name(*p).as_deref() == Some(b"images".as_slice()))
        .filter_map(|p| p.children().last().map(unparen))
        .filter(|v| v.kind() == OBJECT_EXPR)
        .collect()
}

impl Rule for NextImageAnyHost {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY]).text(&["remotePatterns"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !next_config(cx.path()) {
            return;
        }
        let mut found = Vec::new();
        for images in images_objects(cx) {
            let Some(patterns) = calls::property(images, "remotePatterns").map(unparen) else { continue };
            if patterns.kind() != ARRAY_EXPR {
                continue;
            }
            for entry in patterns.children().map(unparen).filter(|e| e.kind() == OBJECT_EXPR) {
                match calls::property(entry, "hostname") {
                    Some(host) if matches!(calls::string(host).as_deref(), Some("**" | "*")) => {
                        found.push(host);
                    }
                    None if !entry.children().any(|m| m.kind() == tx0_ts::kind::SPREAD_ELEMENT) => {
                        found.push(entry);
                    }
                    _ => {}
                }
            }
        }
        for node in found {
            cx.report(node, "this pattern lets the image optimizer fetch from any host")
                .note("list the hosts the site loads images from")
                .emit();
        }
    }
}

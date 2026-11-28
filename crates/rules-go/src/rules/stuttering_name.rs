use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PACKAGE_CLAUSE, RECEIVER, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// `package config; type ConfigLoader struct`: callers write the package name before every
/// exported name, so `config.ConfigLoader` says "config" twice where `config.Loader` says
/// the same once.
///
/// Reported are exported top-level functions and types of a package other than `main`
/// whose name starts with the package name, in any case, followed by an upper-case letter.
pub(crate) struct StutteringName(RuleInfo);

impl StutteringName {
    pub(crate) fn new() -> Self {
        Self(info(
            "stuttering-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an exported name repeats the name of its package",
        ))
    }
}

impl Default for StutteringName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StutteringName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let root = cx.tree().root();
        let Some(package) = root.child(PACKAGE_CLAUSE).and_then(|p| p.child_token(IDENT)) else { return };
        let package = package.text().to_ascii_lowercase();
        if package == b"main" || package.len() < 2 {
            return;
        }
        let mut found = Vec::new();
        for kind in [FUNC_DECL, TYPE_SPEC] {
            for decl in cx.nodes_of(kind) {
                if decl.child(RECEIVER).is_some() {
                    continue;
                }
                let top = decl.parent().is_some_and(|p| p == root)
                    || decl.parent().and_then(tx0_syntax::SyntaxNode::parent).is_some_and(|g| g == root);
                let Some(name) = decl.child_token(IDENT) else { continue };
                let text = name.text();
                let stutters = top
                    && text.first().is_some_and(u8::is_ascii_uppercase)
                    && text.len() > package.len()
                    && text[..package.len()].eq_ignore_ascii_case(&package)
                    && text[package.len()].is_ascii_uppercase();
                if stutters {
                    found.push((decl, name));
                }
            }
        }
        found.sort_by_key(|(_, name)| name.text_range().start);
        for (decl, name) in found {
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(decl),
                format!(
                    "callers write `{}.{}`, which repeats the package name",
                    String::from_utf8_lossy(&package),
                    String::from_utf8_lossy(name.text())
                ),
            )
            .emit();
        }
    }
}

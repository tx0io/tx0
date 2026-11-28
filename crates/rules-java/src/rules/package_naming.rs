use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{PACKAGE_DECL, QUALIFIED_NAME};
use tx0_rule::{Context, Rule};

use super::support::{info_with, naming_param};
use crate::syntax::one_line;

/// Package names in lower case cannot clash with class names, and match directories the
/// same way on every file system. The package a file declares is checked against the
/// parameter `pattern`, by default `[a-z_][a-z0-9_]*(\.[a-z_][a-z0-9_]*)*`.
pub(crate) struct PackageNaming(RuleInfo);

impl PackageNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "package-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the name of a package does not match the configured pattern",
            &naming_param(r"[a-z_][a-z0-9_]*(\.[a-z_][a-z0-9_]*)*"),
        ))
    }
}

impl Default for PackageNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PackageNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let source = cx.string("pattern");
        let Some(pattern) = super::pattern::Pattern::new(source) else { return };
        let found: Vec<_> = cx
            .nodes_of(PACKAGE_DECL)
            .filter_map(|p| p.child(QUALIFIED_NAME))
            .map(|n| (n, one_line(cx, n).replace(' ', "")))
            .filter(|(_, name)| !pattern.matches(name))
            .collect();
        for (node, name) in found {
            cx.report(node, format!("the package name `{name}` does not match `{source}`")).emit();
        }
    }
}

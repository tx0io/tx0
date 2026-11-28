use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{PACKAGE_DECL, QUALIFIED_NAME};

/// Compilers and build tools find a class by its package: `com.example.util.Text` in
/// `com/example/util/Text.java`. A file stored elsewhere is found by some tools and not by
/// others.
///
/// Reported is a `package` declaration whose name, with dots read as slashes, is not the
/// end of the directory that holds the file. Files without a directory in their path are
/// left alone.
pub(crate) struct PackagePathMismatch(RuleInfo);

impl PackagePathMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "package-path-mismatch",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the package a file declares does not match the directories it is stored in",
        ))
    }
}

impl Default for PackagePathMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PackagePathMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        let Some((dir, _)) = path.rsplit_once('/') else { return };
        let Some(decl) = cx.nodes_of(PACKAGE_DECL).next() else { return };
        let Some(name) = decl.child(QUALIFIED_NAME) else { return };
        let package: String = name.tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect();
        let expected = package.replace('.', "/");
        let matches = dir == expected || dir.ends_with(&format!("/{expected}"));
        if !matches {
            cx.report(name, format!("the package `{package}` does not match the directory `{dir}`")).emit();
        }
    }
}

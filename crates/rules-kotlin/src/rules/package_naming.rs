use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Package names are lower case, with the parts joined by dots and without underscores, by
/// the Kotlin coding conventions: `org.example.project`.
pub(crate) struct PackageNaming(RuleInfo);

impl PackageNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "package-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a package name has uppercase letters or underscores",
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
        for header in cx.nodes_of(PACKAGE_HEADER) {
            let Some(name) = header.child(QUALIFIED_NAME) else { continue };
            let written = text(name);
            if written
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c.is_whitespace())
            {
                continue;
            }
            cx.report(name, format!("the package `{}` is not all lower case", one_line(name))).emit();
        }
    }
}

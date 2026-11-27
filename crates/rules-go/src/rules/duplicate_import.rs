use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{DOT, IDENT, IMPORT_SPEC, STRING};
use tx0_rule::{Context, Rule};

use super::info;

/// `import ("net/http"; h "net/http")`: both names refer to the same package, so readers
/// meet two spellings for one thing and must check that they are the same. One import and
/// one name suffice.
///
/// Imports with the same path are reported, unless one of them is a blank or dot import,
/// which serve other purposes.
pub(crate) struct DuplicateImport(RuleInfo);

impl DuplicateImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-import",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a file imports the same package twice under different names",
        ))
    }
}

impl Default for DuplicateImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let specs: Vec<_> = cx
            .nodes_of(IMPORT_SPEC)
            .filter(|s| s.child_token(DOT).is_none() && s.child_token(IDENT).is_none_or(|n| n.text() != b"_"))
            .collect();
        for (i, spec) in specs.iter().enumerate() {
            let Some(path) = spec.child_token(STRING) else { continue };
            let Some(first) =
                specs[..i].iter().find(|s| s.child_token(STRING).is_some_and(|p| p.text() == path.text()))
            else {
                continue;
            };
            let shown = String::from_utf8_lossy(path.text()).into_owned();
            cx.report(*spec, format!("{shown} is already imported"))
                .label(*first, "first imported here")
                .emit();
        }
    }
}

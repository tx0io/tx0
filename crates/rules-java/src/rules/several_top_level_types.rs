use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    ANNOTATION_TYPE_DECL, CLASS_DECL, ENUM_DECL, INTERFACE_DECL, NAME, RECORD_DECL, SOURCE_FILE,
};

/// A type is looked for in the file named after it. A second top-level type in a file is
/// found only by searching, and the compiler reports some uses of it only when that file is
/// compiled first.
///
/// Reported is each top-level type after the first.
pub(crate) struct SeveralTopLevelTypes(RuleInfo);

impl SeveralTopLevelTypes {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-top-level-types",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file declares more than one top-level type",
        ))
    }
}

impl Default for SeveralTopLevelTypes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralTopLevelTypes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(file) = cx.nodes_of(SOURCE_FILE).next() else { return };
        let kinds = [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL];
        let types: Vec<_> = file.children().filter(|c| kinds.contains(&c.kind())).collect();
        for decl in types.into_iter().skip(1) {
            cx.report(decl.child(NAME).unwrap_or(decl), "this is a second top-level type in the file").emit();
        }
    }
}

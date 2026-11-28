use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A file that contains a single class or object is named after it by the Kotlin coding
/// conventions, so the class is found where its name says.
pub(crate) struct FileNameMismatch(RuleInfo);

impl FileNameMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "file-named-after-other-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a file holds a single class or object but is named differently",
        ))
    }
}

impl Default for FileNameMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FileNameMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let root = cx.tree().root();
        let mut declarations = root.children().filter(|c| {
            matches!(c.kind(), CLASS_DECL | OBJECT_DECL | FUN_DECL | PROPERTY_DECL | TYPEALIAS_DECL)
        });
        let (Some(only), None) = (declarations.next(), declarations.next()) else { return };
        if !matches!(only.kind(), CLASS_DECL | OBJECT_DECL) {
            return;
        }
        let Some(name) = only.child(NAME) else { return };
        let path = cx.path();
        let file = path.rsplit('/').next().unwrap_or(path);
        let Some(stem) = file.strip_suffix(".kt") else { return };
        if stem == text(name) || stem.split('.').next() == Some(text(name)) {
            return;
        }
        cx.report(name, format!("`{}` is the only class here, but the file is named `{file}`", text(name)))
            .emit();
    }
}

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Span;
use tx0_java::kind::{
    ANNOTATION_TYPE_DECL, CLASS_DECL, ENUM_DECL, FIELD_DECL, INTERFACE_DECL, METHOD_DECL, MODULE_DECL,
    RECORD_DECL, SOURCE_FILE,
};

/// A source file with only a package declaration, imports or comments is left over from a
/// move or a deletion and only confuses readers looking for code.
///
/// `package-info.java`, which documents a package, is left alone.
pub(crate) struct EmptySourceFile(RuleInfo);

impl EmptySourceFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-source-file",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a source file declares no type, method or module, so it holds nothing to compile",
        ))
    }
}

impl Default for EmptySourceFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptySourceFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let path = cx.path();
        let name = path.rsplit('/').next().unwrap_or(path);
        if name == "package-info.java" || name == "module-info.java" {
            return;
        }
        if !cx.tree().errors().is_empty() {
            return;
        }
        let Some(file) = cx.nodes_of(SOURCE_FILE).next() else { return };
        let kinds = [
            CLASS_DECL,
            INTERFACE_DECL,
            ENUM_DECL,
            RECORD_DECL,
            ANNOTATION_TYPE_DECL,
            METHOD_DECL,
            FIELD_DECL,
            MODULE_DECL,
        ];
        if file.children().any(|c| kinds.contains(&c.kind())) {
            return;
        }
        let end = u32::try_from(cx.text().len().min(1)).unwrap_or(0);
        cx.report_span(Span::new(0, end), String::new(), "this file declares nothing").emit();
    }
}

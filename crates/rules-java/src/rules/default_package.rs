use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    ANNOTATION_TYPE_DECL, CLASS_DECL, ENUM_DECL, FIELD_DECL, INTERFACE_DECL, METHOD_DECL, NAME, PACKAGE_DECL,
    RECORD_DECL, SOURCE_FILE,
};

/// Classes of the unnamed package cannot be imported from any named package, and their
/// simple names can clash with every other class on the class path.
///
/// Reported is the first type declaration of a file without a `package` declaration. Compact
/// source files, whose top level holds methods, are left alone, as is `module-info.java`.
pub(crate) struct DefaultPackage(RuleInfo);

impl DefaultPackage {
    pub(crate) fn new() -> Self {
        Self(info(
            "packageless-file",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class is declared without a package, so other packages cannot import it",
        ))
    }
}

impl Default for DefaultPackage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultPackage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(file) = cx.nodes_of(SOURCE_FILE).next() else { return };
        let mut first_type = None;
        for child in file.children() {
            let kind = child.kind();
            if kind == PACKAGE_DECL || kind == METHOD_DECL || kind == FIELD_DECL {
                return;
            }
            if first_type.is_none()
                && [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL].contains(&kind)
            {
                first_type = Some(child);
            }
        }
        let Some(decl) = first_type else { return };
        cx.report(decl.child(NAME).unwrap_or(decl), "this type is declared in the unnamed package").emit();
    }
}

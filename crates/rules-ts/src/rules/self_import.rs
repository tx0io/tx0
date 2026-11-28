use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{EXPORT_DECL, IMPORT_DECL, STRING};

use super::{info, shape};
use crate::syntax::string_value;

/// A module that imports itself gets its own exports, possibly before they are
/// initialized, and gains nothing it could not refer to directly. It is usually left
/// behind when code is moved between files.
///
/// An import or re-export is reported when its source is `./` followed by the file's own
/// name, with or without its extension, or with the `.js` extension that TypeScript files
/// are imported by.
pub(crate) struct SelfImport(RuleInfo);

impl SelfImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-import",
            Tier::Default,
            Level::Warning,
            &["smell"],
            "an import names the file it is written in",
        ))
    }
}

impl Default for SelfImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let file = cx.path().rsplit('/').next().unwrap_or("");
        let Some((stem, _)) = file.rsplit_once('.') else { return };
        let stem = stem.strip_suffix(".d").unwrap_or(stem);
        if stem.is_empty() || stem == "index" {
            return;
        }
        let names = [
            stem.to_owned(),
            file.to_owned(),
            format!("{stem}.js"),
            format!("{stem}.mjs"),
            format!("{stem}.cjs"),
        ];
        let decls: Vec<_> = cx.nodes_of(IMPORT_DECL).chain(cx.nodes_of(EXPORT_DECL)).collect();
        for decl in decls {
            let Some(source) = decl.child_token(STRING) else { continue };
            let Some(module) = string_value(source.text()) else { continue };
            let Some(name) = module.strip_prefix("./") else { continue };
            if names.iter().any(|n| n == name) {
                cx.report_span(shape::span_of(source), crate::symbol(decl), "this module imports itself")
                    .emit();
            }
        }
    }
}
